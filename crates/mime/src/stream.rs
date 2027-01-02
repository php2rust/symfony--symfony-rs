//! A PHP stream resource as `TextPart`, `DataPart` and `RawMessage` hold
//! one: a shared handle (copies of a part or a message share it, as PHP
//! objects share a resource), seekable or not, that can be closed.
//!
//! Upstream: none

use std::fmt;
use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A reader that can seek.
pub trait ReadSeek: Read + Seek + Send {}

impl<T: Read + Seek + Send> ReadSeek for T {}

enum Handle {
    Seekable(Box<dyn ReadSeek>),
    Forward(Box<dyn Read + Send>),
    /// A forward stream that failed while [`Stream::buffer()`] read it.
    Lost,
    Closed,
}

/// A PHP stream resource.
#[derive(Clone)]
pub struct Stream(Arc<Mutex<Handle>>);

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Stream(resource)")
    }
}

/// Two streams are equal when they are the same resource.
impl PartialEq for Stream {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Stream {}

fn closed() -> io::Error {
    io::Error::other("supplied resource is not a valid stream resource")
}

/// `while (!feof($s)) { $bytes .= fread($s); }`: a stream that does not
/// block is read again until it has more bytes or ends.
pub(crate) fn read_to_eof(reader: &mut dyn Read, bytes: &mut Vec<u8>) -> io::Result<()> {
    loop {
        match reader.read_to_end(bytes) {
            Ok(_) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            Err(error) => return Err(error),
        }
    }
}

fn lost() -> io::Error {
    io::Error::other("the stream failed before its end")
}

impl Stream {
    /// A seekable stream (a file, `php://memory`).
    pub fn seekable(reader: impl Read + Seek + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Handle::Seekable(Box::new(reader)))))
    }

    /// A stream that only reads forward (a pipe, a socket).
    pub fn forward(reader: impl Read + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Handle::Forward(Box::new(reader)))))
    }

    /// `php://memory` after `fwrite($bytes)`: the position at the end.
    pub fn memory(bytes: impl Into<Vec<u8>>) -> Self {
        let bytes = bytes.into();
        let end = bytes.len() as u64;
        let mut cursor = Cursor::new(bytes);
        cursor.set_position(end);
        Self::seekable(cursor)
    }

    fn handle(&self) -> MutexGuard<'_, Handle> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `stream_get_meta_data()['seekable'] && 0 === fseek($s, 0,
    /// SEEK_CUR)`.
    pub fn is_seekable(&self) -> bool {
        match &mut *self.handle() {
            Handle::Seekable(reader) => reader.stream_position().is_ok(),
            Handle::Forward(_) | Handle::Lost | Handle::Closed => false,
        }
    }

    /// `rewind()`.
    pub fn rewind(&self) -> io::Result<()> {
        match &mut *self.handle() {
            Handle::Seekable(reader) => reader.seek(SeekFrom::Start(0)).map(drop),
            Handle::Forward(_) => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "stream does not support seeking",
            )),
            Handle::Lost => Err(lost()),
            Handle::Closed => Err(closed()),
        }
    }

    /// Reads a stream that only goes forward to its end and keeps the
    /// bytes, so that it can be read again. The bytes read before a failure
    /// are lost, so each later use fails too. A stream that can seek is not
    /// changed.
    pub fn buffer(&self) -> io::Result<()> {
        let mut handle = self.handle();
        match &mut *handle {
            Handle::Seekable(_) => Ok(()),
            Handle::Forward(reader) => {
                let mut bytes = Vec::new();
                match read_to_eof(reader, &mut bytes) {
                    Ok(()) => {
                        *handle = Handle::Seekable(Box::new(Cursor::new(bytes)));
                        Ok(())
                    }
                    Err(error) => {
                        *handle = Handle::Lost;
                        Err(error)
                    }
                }
            }
            Handle::Lost => Err(lost()),
            Handle::Closed => Err(closed()),
        }
    }

    /// Runs `f` on the reader at its position.
    pub fn with_reader<T>(&self, f: impl FnOnce(&mut dyn Read) -> T) -> io::Result<T> {
        match &mut *self.handle() {
            Handle::Seekable(reader) => Ok(f(reader)),
            Handle::Forward(reader) => Ok(f(reader)),
            Handle::Lost => Err(lost()),
            Handle::Closed => Err(closed()),
        }
    }

    /// `stream_get_contents($s)`: the rest of the stream.
    pub fn read_rest(&self) -> io::Result<Vec<u8>> {
        self.with_reader(|reader| {
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes).map(|_| bytes)
        })?
    }

    /// `stream_get_contents($s, -1, 0)`: the stream from its start (a
    /// stream that cannot seek is read from where it is).
    pub fn read_all(&self) -> io::Result<Vec<u8>> {
        if self.is_seekable() {
            self.rewind()?;
        }
        self.read_rest()
    }

    /// `fclose()`.
    pub fn close(&self) {
        *self.handle() = Handle::Closed;
    }

    /// Whether the resource is closed (`assertIsClosedResource()`).
    pub fn is_closed(&self) -> bool {
        matches!(*self.handle(), Handle::Closed)
    }
}
