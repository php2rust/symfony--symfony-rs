//! PHP's stream functions on a stream opened through a user stream wrapper
//! (`stream_wrapper_register()`), as `StreamWrapper::createResource()` and
//! `toStream()` open them: `fread()`, `fgets()`, `feof()`, `ftell()`,
//! `fseek()`, `rewind()`, `stream_get_contents()`,
//! `stream_copy_to_stream()`, `stream_set_blocking()`,
//! `stream_set_timeout()` and `stream_get_meta_data()['wrapper_data']`.
//!
//! php-value has no user stream wrappers, so the stream PHP gives is this
//! type, not a `Value::Resource`. Its rules come from PHP 8.4.27 in the
//! oracle (`tests/data/user_stream.json`, recorded by
//! `oracle/recorders/http_client_user_stream.php`), with no PHP source:
//!
//! - PHP keeps a read buffer. A read that the buffer cannot fill asks the
//!   wrapper once for 8192 bytes, then calls `stream_eof()`; it does so
//!   even when the wrapper said it was at its end. A wrapper's `false`
//!   ends the read with `false` and no `stream_eof()` call.
//! - `feof()` is false while the buffer holds bytes; then it is true when
//!   the last `stream_eof()` answer since the last seek was true, and a
//!   new `stream_eof()` call otherwise.
//! - `fseek()` to a later byte that the buffer holds moves in the buffer.
//!   Any other seek (a `SEEK_CUR` one as `SEEK_SET`) drops the buffer and
//!   calls `stream_seek()`, then `stream_tell()` when it succeeds.
//! - `stream_get_contents()` calls `stream_stat()`, then reads until a
//!   read gives nothing; `stream_copy_to_stream()` reads the same way.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::stream::Resource;
use php2rs_compatibility_tools::value::{PhpArray, PhpString};

use crate::exception::Result;

/// PHP's chunk size.
const CHUNK: usize = 8192;

/// `STREAM_OPTION_BLOCKING`.
pub const STREAM_OPTION_BLOCKING: i64 = 1;
/// `STREAM_OPTION_READ_TIMEOUT`.
pub const STREAM_OPTION_READ_TIMEOUT: i64 = 4;

/// The methods of a user stream wrapper class that PHP calls.
pub trait UserWrapper {
    /// `stream_read($count)`: `None` for PHP's `false`.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` the method lets through.
    fn stream_read(&mut self, count: usize) -> Result<Option<Vec<u8>>>;

    /// `stream_eof()`.
    fn stream_eof(&mut self) -> bool;

    /// `stream_tell()`.
    fn stream_tell(&mut self) -> i64;

    /// `stream_seek($offset, $whence)`.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` the method lets through.
    fn stream_seek(&mut self, offset: i64, whence: i64) -> Result<bool>;

    /// `stream_set_option($option, $arg1, $arg2)`.
    fn stream_set_option(&mut self, option: i64, arg1: i64, arg2: Option<i64>) -> bool;

    /// `stream_stat()`: `None` for PHP's `false`.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` the method lets through.
    fn stream_stat(&mut self) -> Result<Option<PhpArray>>;
}

/// A stream PHP opened on a user wrapper.
#[derive(Debug)]
pub struct UserStream<W> {
    wrapper: W,
    /// Bytes read from the wrapper and not given out yet.
    buffer: Vec<u8>,
    /// The stream position PHP reports.
    position: i64,
    /// The last `stream_eof()` answer since the last seek.
    eof: Option<bool>,
}

fn len_i64(len: usize) -> i64 {
    i64::try_from(len).unwrap_or(i64::MAX)
}

impl<W: UserWrapper> UserStream<W> {
    /// The stream `fopen()` gives once the wrapper's `stream_open()`
    /// succeeded.
    pub const fn new(wrapper: W) -> Self {
        Self {
            wrapper,
            buffer: Vec::new(),
            position: 0,
            eof: None,
        }
    }

    /// `stream_get_meta_data($stream)['wrapper_data']`.
    pub const fn wrapper_data(&self) -> &W {
        &self.wrapper
    }

    /// `stream_get_meta_data($stream)['unread_bytes']`: bytes read from
    /// the wrapper and not given out yet.
    pub fn unread_bytes(&self) -> i64 {
        len_i64(self.buffer.len())
    }

    /// The wrapper, to change.
    pub const fn wrapper_mut(&mut self) -> &mut W {
        &mut self.wrapper
    }

    /// One read from the wrapper into the buffer: `false` when it gave
    /// `false`.
    fn fill(&mut self) -> Result<bool> {
        let Some(data) = self.wrapper.stream_read(CHUNK)? else {
            return Ok(false);
        };
        self.buffer.extend_from_slice(&data);
        self.eof = Some(self.wrapper.stream_eof());
        Ok(true)
    }

    fn take(&mut self, length: usize) -> Vec<u8> {
        let length = length.min(self.buffer.len());
        let data: Vec<u8> = self.buffer.drain(..length).collect();
        self.position += len_i64(data.len());
        data
    }

    /// `fread($stream, $length)`: `None` for PHP's `false`.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` from the wrapper.
    pub fn fread(&mut self, length: usize) -> Result<Option<PhpString>> {
        let mut data = self.take(length);
        if data.len() < length {
            if !self.fill()? && data.is_empty() {
                return Ok(None);
            }
            data.extend(self.take(length - data.len()));
        }
        Ok(Some(PhpString::from(data)))
    }

    /// `fgets($stream)`: `None` for PHP's `false`.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` from the wrapper.
    pub fn fgets(&mut self) -> Result<Option<PhpString>> {
        loop {
            if let Some(i) = self.buffer.iter().position(|b| *b == b'\n') {
                return Ok(Some(PhpString::from(self.take(i + 1))));
            }
            if self.eof == Some(true) || !self.fill()? {
                break;
            }
        }
        if self.buffer.is_empty() {
            return Ok(None);
        }
        let length = self.buffer.len();
        Ok(Some(PhpString::from(self.take(length))))
    }

    /// `feof($stream)`.
    pub fn feof(&mut self) -> bool {
        if !self.buffer.is_empty() {
            return false;
        }
        if self.eof == Some(true) {
            return true;
        }
        let eof = self.wrapper.stream_eof();
        self.eof = Some(eof);
        eof
    }

    /// `ftell($stream)`.
    pub const fn ftell(&self) -> i64 {
        self.position
    }

    /// `fseek($stream, $offset, $whence)`: 0 or -1.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` from the wrapper.
    pub fn fseek(&mut self, offset: i64, whence: i64) -> Result<i64> {
        let (offset, whence) = match whence {
            1 => (self.position.saturating_add(offset), 0),
            other => (offset, other),
        };
        if whence == 0
            && offset > self.position
            && offset <= self.position + len_i64(self.buffer.len())
        {
            let skip = usize::try_from(offset - self.position).unwrap_or(0);
            self.take(skip);
            return Ok(0);
        }
        self.buffer.clear();
        if !self.wrapper.stream_seek(offset, whence)? {
            return Ok(-1);
        }
        self.eof = None;
        self.position = self.wrapper.stream_tell();
        Ok(0)
    }

    /// `rewind($stream)`.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` from the wrapper.
    pub fn rewind(&mut self) -> Result<bool> {
        Ok(self.fseek(0, 0)? == 0)
    }

    /// Reads until a read gives nothing.
    fn read_all(&mut self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        while let Some(data) = self.fread(CHUNK)? {
            if data.is_empty() {
                break;
            }
            out.extend_from_slice(data.as_bytes());
        }
        Ok(out)
    }

    /// `stream_get_contents($stream)`.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` from the wrapper.
    pub fn stream_get_contents(&mut self) -> Result<PhpString> {
        self.wrapper.stream_stat()?;
        Ok(PhpString::from(self.read_all()?))
    }

    /// `stream_copy_to_stream($stream, $to)`: the count of bytes written.
    ///
    /// # Errors
    ///
    /// A PHP `\Error` from the wrapper, or the `TypeError` for a closed
    /// target.
    pub fn stream_copy_to_stream(&mut self, to: &Resource) -> Result<i64> {
        let data = self.read_all()?;
        php2rs_compatibility_tools::value::stream::fwrite(to, &data)?;
        Ok(len_i64(data.len()))
    }

    /// `stream_set_blocking($stream, $enable)`.
    pub fn stream_set_blocking(&mut self, enable: bool) -> bool {
        self.wrapper
            .stream_set_option(STREAM_OPTION_BLOCKING, i64::from(enable), None)
    }

    /// `stream_set_timeout($stream, $seconds, $microseconds)`.
    pub fn stream_set_timeout(&mut self, seconds: i64, microseconds: i64) -> bool {
        self.wrapper
            .stream_set_option(STREAM_OPTION_READ_TIMEOUT, seconds, Some(microseconds))
    }
}
