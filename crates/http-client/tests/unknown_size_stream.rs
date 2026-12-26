//! Port of Symfony\Component\HttpClient\Tests\Fixtures\UnknownSizeStream.php:
//! a stream whose size is unknown, seekable or not, for
//! `Psr18ClientTest` and `HttplugClientTest`.
//!
//! Upstream: symfony/http-client Tests/Fixtures/UnknownSizeStream.php

use std::sync::Arc;

use nyholm_psr7::Stream;
use php_value::stream::Resource;
use php_value::{PhpString, Thrown, Value};
use psr_http_message::{Stream as PsrStream, StreamInterface, Whence};

/// `Tests\Fixtures\UnknownSizeStream`: a stream whose size is unknown,
/// seekable or not, over a Nyholm stream.
pub struct UnknownSizeStream {
    inner: PsrStream,
    size: Option<i64>,
    seekable: bool,
    /// What `getSize()` throws, if it does.
    size_error: Option<Thrown>,
}

impl UnknownSizeStream {
    pub fn new(content: &str, seekable: bool) -> Arc<Self> {
        Arc::new(Self {
            inner: Stream::create(content),
            size: None,
            seekable,
            size_error: None,
        })
    }

    /// A stream whose `getSize()` throws `error`.
    pub fn failing(error: Thrown) -> Arc<Self> {
        Arc::new(Self {
            inner: Stream::create("content"),
            size: None,
            seekable: true,
            size_error: Some(error),
        })
    }

    /// A stream of `size` bytes whose file `ftruncate()` changed to
    /// `length` bytes after its size was read.
    pub fn truncated(size: i64, length: usize) -> Arc<Self> {
        Arc::new(Self {
            inner: Stream::create("-".repeat(length).as_str()),
            size: Some(size),
            seekable: true,
            size_error: None,
        })
    }
}

impl StreamInterface for UnknownSizeStream {
    fn to_php_string(&self) -> Result<PhpString, Thrown> {
        self.inner.to_php_string()
    }

    fn close(&self) -> Result<(), Thrown> {
        self.inner.close()
    }

    fn detach(&self) -> Option<Resource> {
        self.inner.detach()
    }

    fn get_size(&self) -> Result<Option<i64>, Thrown> {
        self.size_error.clone().map_or(Ok(self.size), Err)
    }

    fn tell(&self) -> Result<i64, Thrown> {
        self.inner.tell()
    }

    fn eof(&self) -> bool {
        self.inner.eof()
    }

    fn is_seekable(&self) -> bool {
        self.seekable
    }

    fn seek(&self, offset: i64, whence: Whence) -> Result<(), Thrown> {
        if !self.seekable {
            return Err(Thrown::new(
                "RuntimeException",
                "Stream is not seekable.",
                0,
            ));
        }
        self.inner.seek(offset, whence)
    }

    fn rewind(&self) -> Result<(), Thrown> {
        self.seek(0, Whence::Set)
    }

    fn is_writable(&self) -> bool {
        false
    }

    fn write(&self, _string: &[u8]) -> Result<i64, Thrown> {
        Err(Thrown::new(
            "RuntimeException",
            "Stream is not writable.",
            0,
        ))
    }

    fn is_readable(&self) -> bool {
        true
    }

    fn read(&self, length: i64) -> Result<PhpString, Thrown> {
        self.inner.read(length)
    }

    fn get_contents(&self) -> Result<PhpString, Thrown> {
        self.inner.get_contents()
    }

    fn get_metadata(&self, key: Option<&[u8]>) -> Value {
        self.inner.get_metadata(key)
    }
}
