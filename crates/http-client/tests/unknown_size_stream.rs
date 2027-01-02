//! Port of Symfony\Component\HttpClient\Tests\Fixtures\UnknownSizeStream.php:
//! a stream whose size is unknown, seekable or not, for
//! `Psr18ClientTest` and `HttplugClientTest`.
//!
//! Upstream: symfony/http-client Tests/Fixtures/UnknownSizeStream.php

use std::sync::Arc;

use nyholm_psr7::Stream;
use php2rs_compatibility_tools::value::stream::Resource;
use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};
use psr_http_message::{Stream as PsrStream, StreamInterface, Whence};

/// `Tests\Fixtures\UnknownSizeStream`: a stream whose size is unknown,
/// seekable or not, over a Nyholm stream.
pub struct UnknownSizeStream {
    inner: PsrStream,
    size: Option<i64>,
    seek: Seek,
}

/// What `seek()` does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seek {
    Works,
    NotSeekable,
    /// `seek()` throws, although the stream is seekable.
    Fails,
}

impl UnknownSizeStream {
    pub fn new(content: &str, seekable: bool) -> Arc<Self> {
        Arc::new(Self {
            inner: Stream::create(content),
            size: None,
            seek: if seekable {
                Seek::Works
            } else {
                Seek::NotSeekable
            },
        })
    }

    /// The anonymous subclass of `testConsumedBodyWithFailedRewind()`.
    pub fn with_failing_seek(content: &str, size: Option<i64>) -> Arc<Self> {
        Arc::new(Self {
            inner: Stream::create(content),
            size,
            seek: Seek::Fails,
        })
    }

    /// A stream of `size` bytes whose file `ftruncate()` changed to
    /// `length` bytes after its size was read.
    pub fn truncated(size: i64, length: usize) -> Arc<Self> {
        Arc::new(Self {
            inner: Stream::create("-".repeat(length).as_str()),
            size: Some(size),
            seek: Seek::Works,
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
        Ok(self.size)
    }

    fn tell(&self) -> Result<i64, Thrown> {
        self.inner.tell()
    }

    fn eof(&self) -> bool {
        self.inner.eof()
    }

    fn is_seekable(&self) -> bool {
        self.seek != Seek::NotSeekable
    }

    fn seek(&self, offset: i64, whence: Whence) -> Result<(), Thrown> {
        let message = match self.seek {
            Seek::Works => return self.inner.seek(offset, whence),
            Seek::NotSeekable => "Stream is not seekable.",
            Seek::Fails => "Seek failed",
        };
        Err(Thrown::new("RuntimeException", message, 0))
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
