//! PHP's `http://` and `https://` stream wrapper as plain code opens it:
//! `fopen($url, 'r')` with no context, then blocking reads. Registered
//! with php-value's `fopen()` by [`register()`]; the stream is a
//! php-value resource ([`php2rs_compatibility_tools::value::stream::CustomStream`]).
//!
//! Written from PHP 8.4.27's answers (`tests/data/plain_fopen.json`,
//! recorded by `scripts/record.sh http-client-plain-fopen` from
//! `oracle/recorders/http_client_plain_fopen.php`); no PHP source code is
//! used (PLAN.md decision 8). The request goes through this crate's
//! wrapper ([`super::http_wrapper`]) with PHP's defaults (HTTP/1.1,
//! `GET`, `Connection: close`, `default_socket_timeout` 60 s, and for
//! `https://` the checks of the certificate and of its name, with the
//! system's authorities). What the recordings show, and this stream does:
//!
//! - A `3xx` answer with a `Location` is followed (up to 20 times); its
//!   head lines stay in `wrapper_data` before the next answer's.
//! - A `4xx` or `5xx` answer fails: `fopen(<url>): Failed to open stream:
//!   HTTP request failed! <status line>\r\n`.
//! - A chunked body is decoded, and its `Transfer-Encoding` line leaves
//!   `wrapper_data`; a gzip body stays compressed.
//! - `stream_get_meta_data()`: `timed_out`, `blocked`, `eof`,
//!   `wrapper_data`, `wrapper_type` `http`, `stream_type`
//!   `tcp_socket/ssl` (also for `http://`), `mode`, `unread_bytes` (the
//!   body bytes read with the head and not read yet), `seekable` false,
//!   `uri`.
//! - The body bytes that came with the head are buffered (decoded, for a
//!   chunked body): `unread_bytes`. A read gives what is buffered. With
//!   nothing buffered it first waits for the connection. With less than
//!   asked it reads the connection on without waiting: once for a plain
//!   body (and not after a read that waited), again and again for a
//!   chunked body until nothing more is there. One read of the
//!   connection asks for 8192 bytes (PHP's chunk size, in the manual's
//!   page of `fread()`).
//! - The end flag (`eof` of `stream_get_meta_data()`) is set by a read
//!   that finds the connection closed, not by the read that takes the
//!   last bytes. `feof()` answers that flag and, with nothing buffered,
//!   looks at the connection without waiting: a close that came after
//!   the last read sets the flag there.
//! - `fseek()` fails with `fseek(): Stream does not support seeking`;
//!   `ftell()` counts the bytes read; `fstat()` is false (the stream is
//!   not seekable, which [`crate::http_client_trait`] reads); `fwrite()`
//!   answers the length (PHP writes to the socket; here nothing is sent).
//!
//! Not copied: after the last chunk of a chunked body, PHP's next read
//! waits until the server closes the connection and then gives an empty
//! string (the recorded `/open-after-last-chunk`). This stream gives the
//! empty string at once: the values are the same, without the wait.
//!
//! Refused (`Unsupported`): modes other than `r` and `rb`, a `Location`
//! that is neither an absolute URL nor an absolute path, more than 20
//! redirections.
//!
//! Upstream: none

use std::thread;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::dateparse::Unsupported;
use php2rs_compatibility_tools::value::stream::{self, CustomStream, Resource};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::dechunker::Dechunker;
use super::http_wrapper::{self, Failure, HttpContext, HttpStream, Notification, SslOptions};

/// PHP's `default_socket_timeout`.
const TIMEOUT: f64 = 60.0;

/// PHP's `max_redirects`.
const MAX_REDIRECTS: usize = 20;

/// PHP's stream chunk size: what one read of the connection asks for.
const CHUNK: usize = 8192;

/// Makes php-value's `fopen()` open `http://` and `https://` URLs.
pub fn register() {
    stream::register_url_opener("http", open);
    stream::register_url_opener("https", open);
}

/// `fopen($url, $mode)`.
///
/// # Errors
///
/// What this stream does not do (see the module).
pub fn open(url: &[u8], mode: &[u8]) -> Result<Option<Resource>, Unsupported> {
    let unsupported =
        |what: &str| Unsupported(format!("fopen({}): {what}", String::from_utf8_lossy(url)));
    if !matches!(mode, b"r" | b"rb") {
        return Err(unsupported("only modes r and rb are supported"));
    }
    let Ok(original) = std::str::from_utf8(url) else {
        return Err(unsupported("the URL is not UTF-8"));
    };
    let context = HttpContext {
        protocol_version: "1.1".to_owned(),
        method: "GET".to_owned(),
        timeout: TIMEOUT,
        // PHP's defaults: the certificate and its name are checked.
        ssl: SslOptions {
            verify_peer: true,
            verify_peer_name: true,
            ..SslOptions::default()
        },
        ..HttpContext::default()
    };

    let mut target = original.to_owned();
    let mut wrapper_data: Vec<Vec<u8>> = Vec::new();
    for _ in 0..=MAX_REDIRECTS {
        let mut notify = |_: Notification| Ok::<(), ()>(());
        let stream = match http_wrapper::open(&target, &context, &mut notify) {
            Ok(stream) => stream,
            Err(Failure::Warning(e)) => {
                for warning in e.earlier {
                    stream::warn_custom(warning);
                }
                stream::warn_custom(e.message);
                return Ok(None);
            }
            Err(Failure::Thrown(thrown)) => {
                return Err(unsupported(&format!(
                    "{}: {}",
                    thrown.class,
                    thrown.message.to_string_lossy()
                )));
            }
            Err(Failure::Callback(())) => return Ok(None),
        };
        let status_line = stream.wrapper_data.first().cloned().unwrap_or_default();
        let status = status_code(&status_line);
        let location = header(&stream.wrapper_data, b"location");
        let chunked = header(&stream.wrapper_data, b"transfer-encoding")
            .is_some_and(|v| v.eq_ignore_ascii_case(b"chunked"));
        wrapper_data.extend(
            stream
                .wrapper_data
                .iter()
                .filter(|line| !(chunked && starts_with_ignore_case(line, b"transfer-encoding:")))
                .cloned(),
        );

        if (300..400).contains(&status)
            && let Some(location) = location
        {
            stream.close();
            target = resolve(&target, &location)
                .ok_or_else(|| unsupported("a Location that is not an absolute URL or path"))?;
            continue;
        }
        if 400 <= status {
            stream.close();
            let mut message =
                format!("fopen({original}): Failed to open stream: HTTP request failed! ");
            message.push_str(&String::from_utf8_lossy(&status_line));
            message.push_str("\r\n");
            stream::warn_custom(message);
            return Ok(None);
        }

        let mut opened = PlainHttpStream {
            stream,
            wrapper_data,
            uri: original.to_owned(),
            mode: String::from_utf8_lossy(mode).into_owned(),
            dechunker: chunked.then(Dechunker::new),
            buffer: Vec::new(),
            position: 0,
            ended: false,
        };
        opened.buffer_head_bytes();
        return Ok(Some(Resource::custom(opened)));
    }
    Err(unsupported("more than 20 redirections"))
}

/// The status code of a status line (`HTTP/1.1 200 OK`).
fn status_code(line: &[u8]) -> u16 {
    line.split(|&b| b == b' ')
        .nth(1)
        .and_then(|code| std::str::from_utf8(code).ok())
        .and_then(|code| code.parse().ok())
        .unwrap_or(0)
}

fn starts_with_ignore_case(line: &[u8], prefix: &[u8]) -> bool {
    line.len() >= prefix.len() && line[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// The value of the last `name` header line of the last answer.
fn header(lines: &[Vec<u8>], name: &[u8]) -> Option<Vec<u8>> {
    lines.iter().rev().find_map(|line| {
        let colon = line.iter().position(|&b| b == b':')?;
        line[..colon]
            .eq_ignore_ascii_case(name)
            .then(|| line[colon + 1..].trim_ascii().to_vec())
    })
}

/// `location` against `base`: an absolute URL, or an absolute path on
/// `base`'s scheme and authority.
fn resolve(base: &str, location: &[u8]) -> Option<String> {
    let location = std::str::from_utf8(location).ok()?;
    let lower = location.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(location.to_owned());
    }
    if !location.starts_with('/') || location.starts_with("//") {
        return None;
    }
    let scheme_end = base.find("://")? + 3;
    let authority_end = base[scheme_end..]
        .find(['/', '?', '#'])
        .map_or(base.len(), |at| scheme_end + at);
    Some(format!("{}{location}", &base[..authority_end]))
}

/// An open `fopen($url, 'r')` stream.
struct PlainHttpStream {
    stream: HttpStream,
    wrapper_data: Vec<Vec<u8>>,
    uri: String,
    mode: String,
    /// The decoder of a chunked body.
    dechunker: Option<Dechunker>,
    /// PHP's read buffer: body bytes, decoded, that no read has given.
    buffer: Vec<u8>,
    position: i64,
    /// PHP's end flag: a read or `feof()` found the connection closed.
    ended: bool,
}

impl PlainHttpStream {
    /// Buffers the body bytes that came with the head, as PHP has them
    /// in its read buffer when `fopen()` returns.
    fn buffer_head_bytes(&mut self) {
        let with_head = self.stream.unread_bytes();
        if with_head > 0 {
            let mut notify = |_: Notification| Ok::<(), ()>(());
            let raw = self.stream.read(with_head, &mut notify).unwrap_or_default();
            self.buffer_bytes(&raw);
        }
    }

    /// Decodes `raw` into the read buffer. A chunked body that cannot be
    /// decoded ends the stream.
    fn buffer_bytes(&mut self, raw: &[u8]) {
        match self.dechunker.as_mut() {
            Some(dechunker) => match dechunker.dechunk(raw) {
                Ok(decoded) => self.buffer.extend_from_slice(&decoded),
                Err(_) => self.ended = true,
            },
            None => self.buffer.extend_from_slice(raw),
        }
    }

    /// Bytes from the connection, waiting for them: empty at the end.
    fn receive(&mut self) -> Vec<u8> {
        let deadline = Instant::now() + Duration::from_secs_f64(TIMEOUT);
        let mut notify = |_: Notification| Ok::<(), ()>(());
        loop {
            let data = self.stream.read(CHUNK, &mut notify).unwrap_or_default();
            if !data.is_empty() || self.stream.eof() || deadline <= Instant::now() {
                return data;
            }
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// One read of the connection into the read buffer, waiting for
    /// bytes or the close when `wait` says so. A closed connection sets
    /// the end flag. Answers whether the connection gave bytes.
    fn fill(&mut self, wait: bool) -> bool {
        let raw = if wait {
            self.receive()
        } else {
            let mut notify = |_: Notification| Ok::<(), ()>(());
            self.stream.read(CHUNK, &mut notify).unwrap_or_default()
        };
        if raw.is_empty() {
            self.ended |= self.stream.eof();
            return false;
        }
        self.buffer_bytes(&raw);
        !self.ended
    }

    /// Whether a chunked body has its last chunk.
    fn is_complete(&self) -> bool {
        self.dechunker.as_ref().is_some_and(Dechunker::is_finished)
    }

    /// PHP's end flag, once the buffered bytes are read.
    fn at_end(&self) -> bool {
        self.ended && self.buffer.is_empty()
    }
}

impl CustomStream for PlainHttpStream {
    fn read(&mut self, length: usize) -> Result<Option<Vec<u8>>, Thrown> {
        let chunked = self.dechunker.is_some();
        let mut read_connection = false;
        if self.buffer.is_empty() && !self.ended && !self.is_complete() {
            // Nothing is buffered: PHP waits for bytes or the close (for a
            // chunked body, for bytes that decode to something).
            read_connection = true;
            while self.fill(true) && self.buffer.is_empty() && !self.is_complete() {}
        }
        // With less than asked, PHP reads the connection on without
        // waiting: once for a plain body, and not after the read above;
        // for a chunked body until nothing more is there.
        while self.buffer.len() < length && !self.ended && (chunked || !read_connection) {
            read_connection = true;
            if !self.fill(false) {
                break;
            }
        }
        let n = length.min(self.buffer.len());
        let data: Vec<u8> = self.buffer.drain(..n).collect();
        if data.is_empty() {
            self.ended = true;
        }
        self.position += i64::try_from(data.len()).unwrap_or(i64::MAX);
        Ok(Some(data))
    }

    fn write(&mut self, data: &[u8]) -> Result<Option<i64>, Thrown> {
        Ok(Some(i64::try_from(data.len()).unwrap_or(i64::MAX)))
    }

    fn eof(&mut self) -> Result<bool, Thrown> {
        // With nothing buffered, PHP's `feof()` looks at the connection: a
        // close that came after the last read ends the stream here.
        if self.buffer.is_empty() && !self.ended && self.stream.closed() {
            self.ended = true;
        }
        Ok(self.at_end())
    }

    fn tell(&mut self) -> Option<i64> {
        Some(self.position)
    }

    fn seek(&mut self, _offset: i64, _whence: i64) -> Result<i64, Thrown> {
        stream::warn_custom("fseek(): Stream does not support seeking".to_owned());
        Ok(-1)
    }

    fn contents(&mut self, length: Option<usize>) -> Result<Option<Vec<u8>>, Thrown> {
        let mut out = Vec::new();
        while !self.at_end() && length.is_none_or(|l| out.len() < l) {
            let want = length.map_or(8192, |l| (l - out.len()).min(8192));
            let Some(data) = self.read(want)? else { break };
            out.extend_from_slice(&data);
        }
        Ok(Some(out))
    }

    fn meta_data(&mut self) -> PhpArray {
        let mut meta = PhpArray::new();
        meta.insert("timed_out", self.stream.timed_out().into());
        meta.insert("blocked", true.into());
        meta.insert("eof", self.at_end().into());
        let mut lines = PhpArray::new();
        for (i, line) in (0_i64..).zip(&self.wrapper_data) {
            lines.insert(i, Value::String(line.clone().into()));
        }
        meta.insert("wrapper_data", Value::Array(lines));
        meta.insert("wrapper_type", "http".into());
        meta.insert("stream_type", "tcp_socket/ssl".into());
        meta.insert("mode", self.mode.as_str().into());
        let unread = self.stream.unread_bytes() + self.buffer.len();
        meta.insert(
            "unread_bytes",
            i64::try_from(unread).unwrap_or(i64::MAX).into(),
        );
        meta.insert("seekable", false.into());
        meta.insert("uri", self.uri.as_str().into());
        meta
    }

    fn flush(&mut self) -> Result<bool, Thrown> {
        // No write is buffered.
        Ok(true)
    }

    fn stat(&mut self) -> Result<Option<PhpArray>, Thrown> {
        // The http:// wrapper stats nothing.
        Ok(None)
    }

    fn close(&mut self) {
        self.stream.close();
    }
}
