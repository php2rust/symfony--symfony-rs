//! The stream a question reads its answer from (PHP's `$inputStream`): a
//! stream resource, or `STDIN`.
//!
//! php-value's streams cover `php://memory`, `php://temp`, `data:` URIs and
//! files, which is what `setStream()` is given in tests and by the
//! testers. `STDIN` is not one of them (php-value refuses `php://stdin`),
//! so it is its own case here: the process's standard input, read through
//! one thread that owns it, so that a read can wait with a timeout as
//! `stream_select()` does.
//!
//! Upstream: none

use std::collections::VecDeque;
use std::io::{IsTerminal, Read};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::{Key, PhpString, Value};

use crate::exception::{ConsoleError, Result};

/// `$inputStream`.
#[derive(Debug, Clone)]
pub enum InputStream {
    /// A stream resource (`fopen()`).
    Resource(Resource),
    /// `\STDIN`.
    Stdin,
}

impl PartialEq for InputStream {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Resource(a), Self::Resource(b)) => a.same(b),
            (Self::Stdin, Self::Stdin) => true,
            _ => false,
        }
    }
}

impl From<Resource> for InputStream {
    fn from(resource: Resource) -> Self {
        Self::Resource(resource)
    }
}

/// A PHP error a stream function threw (a closed stream's `TypeError`).
fn thrown(error: &php_value::Thrown) -> ConsoleError {
    ConsoleError::Other {
        class: error.class.clone(),
        message: String::from_utf8_lossy(error.message.as_bytes()).into_owned(),
    }
}

impl InputStream {
    /// `fread($stream, $length)`: `None` for PHP's `false`.
    pub fn fread(&self, length: usize) -> Result<Option<Vec<u8>>> {
        match self {
            Self::Resource(resource) => {
                let length = i64::try_from(length).unwrap_or(i64::MAX);
                Ok(stream::fread(resource, length)
                    .map_err(|e| thrown(&e))?
                    .map(|s| s.as_bytes().to_vec()))
            }
            Self::Stdin => Ok(Some(stdin().read(length))),
        }
    }

    /// `feof($stream)`.
    pub fn feof(&self) -> Result<bool> {
        match self {
            Self::Resource(resource) => stream::feof(resource).map_err(|e| thrown(&e)),
            Self::Stdin => Ok(stdin().eof),
        }
    }

    /// `ftell($stream)`: `None` for PHP's `false`.
    pub fn ftell(&self) -> Result<Option<i64>> {
        match self {
            Self::Resource(resource) => stream::ftell(resource).map_err(|e| thrown(&e)),
            Self::Stdin => Ok(None),
        }
    }

    /// `fseek($stream, $offset)`.
    pub fn fseek(&self, offset: i64) -> Result<i64> {
        match self {
            Self::Resource(resource) => {
                stream::fseek(resource, offset, stream::SEEK_SET).map_err(|e| thrown(&e))
            }
            Self::Stdin => Ok(-1),
        }
    }

    /// `rewind($stream)`.
    pub fn rewind(&self) -> Result<bool> {
        match self {
            Self::Resource(resource) => stream::rewind(resource).map_err(|e| thrown(&e)),
            Self::Stdin => Ok(false),
        }
    }

    /// `fwrite($stream, $data)`.
    pub fn fwrite(&self, data: &[u8]) -> Result<Option<i64>> {
        match self {
            Self::Resource(resource) => stream::fwrite(resource, data).map_err(|e| thrown(&e)),
            Self::Stdin => Ok(None),
        }
    }

    /// `stream_get_contents($stream)`: the rest of the stream.
    pub fn get_contents(&self) -> Result<Vec<u8>> {
        Ok(match self {
            Self::Resource(resource) => stream::stream_get_contents(resource, None, -1)
                .map_err(|e| thrown(&e))?
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec()),
            Self::Stdin => {
                let mut bytes = Vec::new();
                loop {
                    let chunk = stdin().read(8192);
                    if chunk.is_empty() {
                        break;
                    }
                    bytes.extend(chunk);
                }
                bytes
            }
        })
    }

    /// `stream_copy_to_stream($this, $target)`: the rest of this stream,
    /// written to `target`.
    pub fn copy_to(&self, target: &Self) -> Result<()> {
        target.fwrite(&self.get_contents()?)?;
        Ok(())
    }

    /// One entry of `stream_get_meta_data($stream)`.
    fn meta(&self, name: &str) -> Result<Option<Value>> {
        match self {
            Self::Resource(resource) => Ok(stream::stream_get_meta_data(resource)
                .map_err(|e| thrown(&e))?
                .get(&Key::from(name))
                .cloned()),
            // PHP's STDIN: a plain file stream on fd 0, opened "r".
            Self::Stdin => Ok(match name {
                "uri" => Some(Value::from("php://stdin")),
                "mode" => Some(Value::from("r")),
                "seekable" => Some(Value::Bool(false)),
                "blocked" => Some(Value::Bool(true)),
                _ => None,
            }),
        }
    }

    /// `stream_get_meta_data($stream)['uri']`.
    pub fn uri(&self) -> Result<Option<PhpString>> {
        Ok(self.meta("uri")?.and_then(|v| v.as_string().cloned()))
    }

    /// `stream_get_meta_data($stream)['mode']`.
    pub fn mode(&self) -> Result<Option<PhpString>> {
        Ok(self.meta("mode")?.and_then(|v| v.as_string().cloned()))
    }

    /// `stream_get_meta_data($stream)['seekable']`.
    pub fn seekable(&self) -> Result<Option<bool>> {
        Ok(self.meta("seekable")?.map(|v| v.is_truthy()))
    }

    /// `stream_get_meta_data($stream)['blocked'] ?? true`.
    pub fn blocked(&self) -> Result<bool> {
        Ok(self.meta("blocked")?.is_none_or(|v| v.is_truthy()))
    }

    /// `stream_isatty($stream)`.
    pub fn is_tty(&self) -> bool {
        match self {
            Self::Resource(_) => false,
            Self::Stdin => std::io::stdin().is_terminal(),
        }
    }

    /// `stream_select([$stream], ..., $seconds)`: whether input is ready
    /// before `timeout` (a stream resource always is).
    pub fn wait_readable(&self, timeout: Duration) -> bool {
        match self {
            Self::Resource(_) => true,
            Self::Stdin => stdin().wait(Some(timeout)),
        }
    }

    /// `fopen($uri, $mode)` of this stream's own URI and mode: a new
    /// handle (an empty stream for `php://memory`; standard input again
    /// for `php://stdin`). `None` for PHP's `false`.
    #[expect(clippy::unused_self, reason = "fopen() of the stream's own URI")]
    pub fn reopen(&self, uri: &[u8], mode: &[u8]) -> Result<Option<Self>> {
        if uri == b"php://stdin" {
            return Ok(Some(Self::Stdin));
        }
        stream::fopen(uri, mode)
            .map(|r| r.map(Self::Resource))
            .map_err(|e| ConsoleError::Runtime(e.to_string()))
    }
}

/// Standard input, as one PHP `STDIN` stream: what was read but not yet
/// taken, and whether the end was reached.
struct Stdin {
    receiver: Receiver<Vec<u8>>,
    buffer: VecDeque<u8>,
    eof: bool,
}

impl Stdin {
    /// Waits for input, at most `timeout`: whether there is some (or the
    /// end of the input) to read.
    fn wait(&mut self, timeout: Option<Duration>) -> bool {
        if !self.buffer.is_empty() || self.eof {
            return true;
        }
        let received = match timeout {
            Some(timeout) => match self.receiver.recv_timeout(timeout) {
                Ok(bytes) => bytes,
                Err(RecvTimeoutError::Timeout) => return false,
                Err(RecvTimeoutError::Disconnected) => Vec::new(),
            },
            None => self.receiver.recv().unwrap_or_default(),
        };
        if received.is_empty() {
            self.eof = true;
        }
        self.buffer.extend(received);
        true
    }

    /// `fread(STDIN, $length)`: blocks until some input or the end, then
    /// gives at most `length` bytes ("" at the end).
    fn read(&mut self, length: usize) -> Vec<u8> {
        self.wait(None);
        let take = length.min(self.buffer.len());
        self.buffer.drain(..take).collect()
    }
}

/// The process's standard input. The first use starts the thread that
/// reads it; an empty chunk means the end of the input.
fn stdin() -> MutexGuard<'static, Stdin> {
    static STDIN: OnceLock<Mutex<Stdin>> = OnceLock::new();
    STDIN
        .get_or_init(|| {
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let mut stdin = std::io::stdin().lock();
                let mut chunk = [0_u8; 8192];
                loop {
                    let read = stdin.read(&mut chunk).unwrap_or(0);
                    if sender.send(chunk[..read].to_vec()).is_err() || read == 0 {
                        break;
                    }
                }
            });
            Mutex::new(Stdin {
                receiver,
                buffer: VecDeque::new(),
                eof: false,
            })
        })
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}
