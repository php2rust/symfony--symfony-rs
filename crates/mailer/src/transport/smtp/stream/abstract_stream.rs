//! Port of Symfony\Component\Mailer\Transport\Smtp\Stream\AbstractStream.php:
//! the wire of an SMTP transport: writes, line reads with PHP's `fgets()`
//! errors, the debug log and `replace()`.
//!
//! PHP keeps the stream resources in protected properties that the
//! subclasses set. Here a stream holds an [`AbstractStream`] (its
//! [`StreamIo`] and the debug log), and the [`Stream`] trait's default
//! methods are the base class's methods. `DummyStream`-like streams of the
//! tests implement [`Stream`] with their own `write()` and `readLine()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Stream/AbstractStream.php

use std::any::Any;
use std::fmt::Write as _;
use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::exception::{Error, Result};

/// The open resources of a stream (`$in` and `$out`): one object, as a
/// socket is both.
pub trait StreamIo: Any + Send {
    /// `fwrite()`: the number of bytes written.
    ///
    /// # Errors
    ///
    /// The write error.
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize>;

    /// `fflush()`.
    ///
    /// # Errors
    ///
    /// The flush error.
    fn flush(&mut self) -> io::Result<()>;

    /// `fread()`: 0 at the end of the stream.
    ///
    /// # Errors
    ///
    /// The read error; a timeout is `WouldBlock` or `TimedOut`.
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize>;

    /// `stream_select()` on the read side with no timeout: whether a read
    /// would not block (data, the end of the stream or an error).
    fn poll_readable(&mut self) -> bool;

    /// The resource, owned (for `stream_socket_enable_crypto()`).
    fn into_any(self: Box<Self>) -> Box<dyn Any + Send>;
}

/// Whether a read from `socket` would not block.
pub(crate) fn socket_readable(socket: &TcpStream) -> bool {
    if socket.set_nonblocking(true).is_err() {
        return false;
    }
    let readable = !matches!(
        socket.peek(&mut [0; 1]),
        Err(error) if error.kind() == ErrorKind::WouldBlock
    );
    // the socket was blocking before; a failure here shows at the next read
    let _ = socket.set_nonblocking(false);
    readable
}

impl StreamIo for TcpStream {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Write::write(self, bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Write::flush(self)
    }

    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        Read::read(self, buffer)
    }

    fn poll_readable(&mut self) -> bool {
        socket_readable(self)
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

/// The text of an I/O error as PHP's warnings give it: the C library's
/// message, without Rust's ` (os error N)`.
pub(crate) fn error_text(error: &io::Error) -> String {
    let text = error.to_string();
    match text.rfind(" (os error ") {
        Some(position) if text.ends_with(')') => text[..position].to_owned(),
        _ => text,
    }
}

/// `(new \DateTimeImmutable())->format('Y-m-d\TH:i:s.up')` in UTC (PHP's
/// default time zone): `p` is `Z` for UTC.
fn timestamp() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = now.as_secs();
    let days = i64::try_from(seconds / 86_400).unwrap_or_default();
    let time = seconds % 86_400;
    // civil_from_days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:06}Z",
        time / 3_600,
        time / 60 % 60,
        time % 60,
        now.subsec_micros()
    )
}

/// `abstract class AbstractStream`: its state.
#[derive(Default)]
pub struct AbstractStream {
    /// `$this->in` and `$this->out`.
    io: Option<Box<dyn StreamIo>>,
    /// What was read and not yet returned (PHP's stream buffer).
    buffer: Vec<u8>,
    /// `feof($this->out)` once the buffer is empty.
    eof: bool,
    /// `$this->debug`.
    debug: String,
}

impl std::fmt::Debug for AbstractStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AbstractStream")
            .field("open", &self.io.is_some())
            .finish_non_exhaustive()
    }
}

impl AbstractStream {
    /// A stream with no resources yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// A stream whose `$in` and `$out` are `io`.
    pub fn with_io(io: Box<dyn StreamIo>) -> Self {
        let mut stream = Self::new();
        stream.set_io(io);
        stream
    }

    /// Sets `$in` and `$out`.
    pub fn set_io(&mut self, io: Box<dyn StreamIo>) {
        self.io = Some(io);
        self.buffer.clear();
        self.eof = false;
    }

    /// Takes `$in` and `$out` away (to wrap them in TLS).
    pub fn take_io(&mut self) -> Option<Box<dyn StreamIo>> {
        self.io.take()
    }

    /// The resources, if open.
    pub fn io_mut(&mut self) -> Option<&mut dyn StreamIo> {
        self.io.as_deref_mut()
    }

    /// `write($bytes, $debug)`.
    ///
    /// # Errors
    ///
    /// The `TransportException` when the bytes cannot be written.
    pub fn write(&mut self, bytes: &[u8], debug: bool) -> Result<()> {
        if debug {
            let timestamp = timestamp();
            let text = String::from_utf8_lossy(trim(bytes)).into_owned();
            for line in text.split('\n') {
                let _ = writeln!(self.debug, "[{timestamp}] > {line}");
            }
        }
        let unable = || Error::transport("Unable to write bytes on the wire.");
        let io = self.io.as_deref_mut().ok_or_else(unable)?;
        let mut written = 0;
        while written < bytes.len() {
            match io.write(&bytes[written..]) {
                Ok(0) | Err(_) => return Err(unable()),
                Ok(count) => written += count,
            }
        }
        Ok(())
    }

    /// `flush()`.
    pub fn flush(&mut self) {
        if let Some(io) = self.io.as_deref_mut() {
            // fflush()'s result is not checked upstream
            let _ = io.flush();
        }
    }

    /// `terminate()`: the resources are closed.
    pub fn terminate(&mut self) {
        self.io = None;
        self.buffer.clear();
        self.eof = false;
    }

    /// `readLine()`: the next line with its `\n`, `''` at the end of the
    /// stream. `description` is `getReadConnectionDescription()`.
    ///
    /// # Errors
    ///
    /// The `TransportException` of a timeout, of a connection closed
    /// before a line, or of a read error.
    pub fn read_line(&mut self, description: &str) -> Result<Vec<u8>> {
        if self.eof && self.buffer.is_empty() {
            return Ok(Vec::new());
        }
        let line = loop {
            if let Some(position) = self.buffer.iter().position(|&b| b == b'\n') {
                break self.buffer.drain(..=position).collect::<Vec<u8>>();
            }
            if self.eof {
                if self.buffer.is_empty() {
                    return Err(Error::transport(format!(
                        "Connection to \"{description}\" has been closed unexpectedly."
                    )));
                }
                break std::mem::take(&mut self.buffer);
            }
            let Some(io) = self.io.as_deref_mut() else {
                return Err(Error::transport(format!(
                    "Connection to \"{description}\" has been closed unexpectedly."
                )));
            };
            let mut chunk = [0; 8_192];
            match io.read(&mut chunk) {
                Ok(0) => self.eof = true,
                Ok(count) => self.buffer.extend_from_slice(&chunk[..count]),
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    if self.buffer.is_empty() {
                        return Err(Error::transport(format!(
                            "Connection to \"{description}\" timed out."
                        )));
                    }
                    break std::mem::take(&mut self.buffer);
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => {
                    // upstream's sprintf() takes the description and the
                    // last error as one argument
                    return Err(Error::transport(format!(
                        "Unable to read from connection to \"{description}fgets(): {}\": ",
                        error_text(&error)
                    )));
                }
            }
        };
        let _ = write!(
            self.debug,
            "[{}] < {}",
            timestamp(),
            String::from_utf8_lossy(&line)
        );
        Ok(line)
    }

    /// `hasPendingData()`: whether the server sent data not read yet.
    pub fn has_pending_data(&mut self) -> bool {
        let Some(io) = self.io.as_deref_mut() else {
            return false;
        };
        !self.buffer.is_empty() || io.poll_readable()
    }

    /// `getDebug()`: the log, which is emptied.
    pub fn get_debug(&mut self) -> String {
        std::mem::take(&mut self.debug)
    }
}

/// `trim()`'s characters.
fn trim(bytes: &[u8]) -> &[u8] {
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b);
    let start = bytes
        .iter()
        .position(|b| !is_space(b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !is_space(b))
        .map_or(start, |p| p + 1);
    &bytes[start..end]
}

/// `AbstractStream::replace($from, $to, $chunks)`: the chunks with each
/// `$from` replaced, also across chunk borders.
pub fn replace(from: &[u8], to: &[u8], chunks: impl IntoIterator<Item = Vec<u8>>) -> Vec<Vec<u8>> {
    if from.is_empty() {
        return chunks.into_iter().collect();
    }
    let mut out = Vec::new();
    let mut carry: Vec<u8> = Vec::new();
    for chunk in chunks {
        let mut joined = std::mem::take(&mut carry);
        joined.extend_from_slice(&chunk);
        if joined.is_empty() {
            continue;
        }
        if let Some((last, rest)) = split(&joined, from)
            .as_deref()
            .and_then(<[&[u8]]>::split_last)
        {
            // explode(), array_pop() and implode() with a trailing $to
            carry = last.to_vec();
            let mut replaced = rest.join(to);
            replaced.extend_from_slice(to);
            out.push(replaced);
        } else {
            carry = joined;
        }
        if carry.len() > from.len() {
            let tail = carry.split_off(carry.len() - from.len());
            out.push(std::mem::replace(&mut carry, tail));
        }
    }
    if !carry.is_empty() {
        out.push(carry);
    }
    out
}

/// `explode($from, $chunk)` when `$chunk` contains `$from`.
fn split<'a>(haystack: &'a [u8], needle: &[u8]) -> Option<Vec<&'a [u8]>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut position = 0;
    while position + needle.len() <= haystack.len() {
        if &haystack[position..position + needle.len()] == needle {
            parts.push(&haystack[start..position]);
            position += needle.len();
            start = position;
        } else {
            position += 1;
        }
    }
    if parts.is_empty() {
        return None;
    }
    parts.push(&haystack[start..]);
    Some(parts)
}

/// `class AbstractStream`'s methods: a stream implements the abstract ones
/// and holds an [`AbstractStream`] for the others. The methods of
/// `SocketStream` that the ESMTP transport calls on any stream
/// (`disableTls()`, `isTLS()`, `setHost()`, `setPort()`, `startTLS()`)
/// are here too, as in the tests' `DummyStream`.
pub trait Stream: Any + Send {
    /// The base class's state.
    fn base(&mut self) -> &mut AbstractStream;

    /// `initialize()`.
    ///
    /// # Errors
    ///
    /// The `TransportException` when the stream cannot be opened.
    fn initialize(&mut self) -> Result<()>;

    /// `getReadConnectionDescription()`.
    fn read_connection_description(&self) -> String;

    /// `write($bytes, $debug)`.
    ///
    /// # Errors
    ///
    /// The `TransportException` when the bytes cannot be written.
    fn write(&mut self, bytes: &[u8], debug: bool) -> Result<()> {
        self.base().write(bytes, debug)
    }

    /// `flush()`.
    ///
    /// # Errors
    ///
    /// None from the base class.
    fn flush(&mut self) -> Result<()> {
        self.base().flush();
        Ok(())
    }

    /// `terminate()`.
    ///
    /// # Errors
    ///
    /// The `TransportException` of a process that failed.
    fn terminate(&mut self) -> Result<()> {
        self.base().terminate();
        Ok(())
    }

    /// `readLine()`.
    ///
    /// # Errors
    ///
    /// See [`AbstractStream::read_line`].
    fn read_line(&mut self) -> Result<Vec<u8>> {
        let description = self.read_connection_description();
        self.base().read_line(&description)
    }

    /// `hasPendingData()`.
    fn has_pending_data(&mut self) -> bool {
        self.base().has_pending_data()
    }

    /// `getDebug()`.
    fn get_debug(&mut self) -> String {
        self.base().get_debug()
    }

    /// `disableTls()`.
    fn disable_tls(&mut self) {}

    /// `isTLS()`.
    fn is_tls(&self) -> bool {
        false
    }

    /// `setHost()`.
    fn set_host(&mut self, _host: &str) {}

    /// `setPort()`.
    fn set_port(&mut self, _port: i64) {}

    /// `startTLS()`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for a stream without the method.
    fn start_tls(&mut self) -> Result<bool> {
        Err(Error::new(
            crate::exception::Class::Other(vec!["Error".to_owned(), "Throwable".to_owned()]),
            "Call to undefined method startTLS()",
        ))
    }
}
