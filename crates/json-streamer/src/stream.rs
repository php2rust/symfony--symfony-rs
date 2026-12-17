//! The PHP stream resources that the readers take (`$stream`): an
//! in-memory `php://temp` or `php://memory` stream, which can seek, and a
//! stream that cannot seek, such as one end of `stream_socket_pair()`.
//! A [`Stream`] is a handle: its clones share the stream and its
//! position, as PHP's resource does.
//!
//! Upstream: none

use std::io::Read;
use std::sync::{Arc, Mutex, PoisonError};

/// What a [`Stream`] reads from.
enum Source {
    /// `php://temp`, `php://memory`: bytes and a position.
    Memory { bytes: Vec<u8>, position: usize },
    /// A stream that reads forward only.
    Forward {
        reader: Box<dyn Read + Send>,
        position: usize,
    },
}

/// A stream and its end-of-file flag (`feof()`).
struct State {
    source: Source,
    eof: bool,
    /// The bytes read so far, as a user stream wrapper's `stream_read()`
    /// counts what it returns.
    bytes_read: usize,
}

/// A PHP stream resource.
#[derive(Clone)]
pub struct Stream(Arc<Mutex<State>>);

impl std::fmt::Debug for Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stream")
    }
}

/// `fseek()`'s `$whence`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whence {
    /// `SEEK_SET`.
    Set,
    /// `SEEK_CUR`.
    Current,
    /// `SEEK_END`.
    End,
}

impl Stream {
    fn of(source: Source) -> Self {
        Self(Arc::new(Mutex::new(State {
            source,
            eof: false,
            bytes_read: 0,
        })))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `fopen('php://temp', 'w+')`: an empty stream that can seek.
    pub fn temp() -> Self {
        Self::of(Source::Memory {
            bytes: Vec::new(),
            position: 0,
        })
    }

    /// A `php://temp` stream that holds `bytes`, at position 0.
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self::of(Source::Memory {
            bytes: bytes.into(),
            position: 0,
        })
    }

    /// A stream that reads `reader` forward and cannot seek, as a socket.
    pub fn forward(reader: impl Read + Send + 'static) -> Self {
        Self::of(Source::Forward {
            reader: Box::new(reader),
            position: 0,
        })
    }

    /// `stream_get_meta_data($stream)['seekable']`.
    pub fn seekable(&self) -> bool {
        matches!(self.state().source, Source::Memory { .. })
    }

    /// `ftell()`.
    pub fn tell(&self) -> usize {
        match self.state().source {
            Source::Memory { position, .. } | Source::Forward { position, .. } => position,
        }
    }

    /// `feof()`.
    pub fn eof(&self) -> bool {
        self.state().eof
    }

    /// `fwrite()`: the number of bytes written (0 for a stream that cannot
    /// be written).
    pub fn write(&self, data: &[u8]) -> usize {
        let mut state = self.state();
        match &mut state.source {
            Source::Memory { bytes, position } => {
                let end = *position + data.len();
                if bytes.len() < *position {
                    bytes.resize(*position, 0);
                }
                if bytes.len() < end {
                    bytes.resize(end, 0);
                }
                bytes[*position..end].copy_from_slice(data);
                *position = end;
                data.len()
            }
            Source::Forward { .. } => 0,
        }
    }

    /// `fseek()`: whether the position moved (`0` in PHP) or not (`-1`).
    pub fn seek(&self, offset: i64, whence: Whence) -> bool {
        let mut state = self.state();
        let State { source, eof, .. } = &mut *state;
        let Source::Memory { bytes, position } = source else {
            return false;
        };
        let base = match whence {
            Whence::Set => 0,
            Whence::Current => *position,
            Whence::End => bytes.len(),
        };
        let Some(target) = i64::try_from(base)
            .ok()
            .and_then(|b| b.checked_add(offset))
            .and_then(|t| usize::try_from(t).ok())
        else {
            return false;
        };
        *position = target;
        *eof = false;
        true
    }

    /// `rewind()`.
    pub fn rewind(&self) -> bool {
        self.seek(0, Whence::Set)
    }

    /// `fread()`: at most `length` bytes from the position.
    pub fn read(&self, length: usize) -> Vec<u8> {
        let mut state = self.state();
        let State {
            source,
            eof,
            bytes_read,
        } = &mut *state;
        let out = match source {
            Source::Memory { bytes, position } => {
                let start = (*position).min(bytes.len());
                let end = start.saturating_add(length).min(bytes.len());
                let out = bytes[start..end].to_vec();
                *position = (*position).max(end);
                if *position >= bytes.len() {
                    *eof = true;
                }
                out
            }
            Source::Forward { reader, position } => {
                let mut out = Vec::new();
                let mut buffer = vec![0; length.min(8192)];
                while out.len() < length {
                    let want = (length - out.len()).min(buffer.len());
                    match reader.read(&mut buffer[..want]) {
                        Ok(0) | Err(_) => {
                            *eof = true;
                            break;
                        }
                        Ok(n) => out.extend_from_slice(&buffer[..n]),
                    }
                }
                *position += out.len();
                out
            }
        };
        *bytes_read += out.len();
        out
    }

    /// How many bytes the reads of the stream returned so far.
    pub fn bytes_read(&self) -> usize {
        self.state().bytes_read
    }

    /// `stream_get_contents($stream, $length ?? -1, $offset ?? -1)`: the
    /// bytes from `offset` (the stream seeks there when it is elsewhere),
    /// at most `length` of them; `None` (PHP's `false`) when the stream
    /// cannot seek there.
    pub fn get_contents(&self, length: Option<usize>, offset: Option<usize>) -> Option<Vec<u8>> {
        if let Some(offset) = offset
            && offset != self.tell()
            && !self.seek(i64::try_from(offset).ok()?, Whence::Set)
        {
            return None;
        }
        Some(self.read(length.unwrap_or(usize::MAX)))
    }
}
