//! A PHP stream resource as `TextPart`, `DataPart` and `RawMessage` hold
//! one: a shared handle (copies of a part or a message share it, as PHP
//! objects share a resource), seekable or not, that can be closed.
//!
//! Upstream: none

use std::fmt;
use std::io::{self, BufRead, BufReader, Cursor, Read, Seek, SeekFrom};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A reader that can seek.
pub trait ReadSeek: Read + Seek + Send {}

impl<T: Read + Seek + Send> ReadSeek for T {}

enum Handle {
    Seekable(Box<dyn ReadSeek>),
    Forward(Box<dyn Read + Send>),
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
            Handle::Forward(_) | Handle::Closed => false,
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
            Handle::Closed => Err(closed()),
        }
    }

    /// Runs `f` on the reader at its position.
    pub fn with_reader<T>(&self, f: impl FnOnce(&mut dyn Read) -> T) -> io::Result<T> {
        match &mut *self.handle() {
            Handle::Seekable(reader) => Ok(f(reader)),
            Handle::Forward(reader) => Ok(f(reader)),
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

    /// `while (false !== $line = fgets($s))`: the lines left, each with
    /// its `\n`, the last one as it is.
    pub fn read_lines(&self) -> io::Result<Vec<Vec<u8>>> {
        self.with_reader(|reader| {
            let mut reader = BufReader::new(reader);
            let mut lines = Vec::new();
            loop {
                let mut line = Vec::new();
                if reader.read_until(b'\n', &mut line)? == 0 {
                    return Ok(lines);
                }
                lines.push(line);
            }
        })?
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
