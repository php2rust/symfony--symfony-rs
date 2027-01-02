//! Port of Symfony\Component\Mime\RawMessage.
//!
//! A `RawMessage` is a handle to one PHP object: copies share it, and the
//! stream it holds is closed when the last copy goes (`__destruct()`). A
//! `\Generator` is a Rust iterator, used once; an array or other
//! `Traversable` is a list of chunks. `toIterable()`'s generator is the
//! list of chunks it yields.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime RawMessage.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::encoder::READ_LENGTH;
use crate::exception::{Class, Error, Result};
use crate::stream::Stream;

/// The `$message` of a [`RawMessage`] (`iterable<string>|string|resource`).
pub enum RawBody {
    /// A string.
    String(Vec<u8>),
    /// An array or a `Traversable` other than a generator: read again on
    /// each use.
    Chunks(Vec<Vec<u8>>),
    /// A `\Generator`: read once.
    Generator(Box<dyn Iterator<Item = Vec<u8>> + Send>),
    /// A stream resource.
    Stream(Stream),
}

impl fmt::Debug for RawBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(s) => f
                .debug_tuple("String")
                .field(&String::from_utf8_lossy(s))
                .finish(),
            Self::Chunks(c) => f.debug_tuple("Chunks").field(&c.len()).finish(),
            Self::Generator(_) => f.write_str("Generator"),
            Self::Stream(s) => f.debug_tuple("Stream").field(s).finish(),
        }
    }
}

impl From<&str> for RawBody {
    fn from(value: &str) -> Self {
        Self::String(value.as_bytes().to_vec())
    }
}

impl From<Vec<u8>> for RawBody {
    fn from(value: Vec<u8>) -> Self {
        Self::String(value)
    }
}

impl From<Stream> for RawBody {
    fn from(value: Stream) -> Self {
        Self::Stream(value)
    }
}

#[derive(Debug)]
struct State {
    message: RawBody,
    /// `$isGeneratorClosed`.
    generator_closed: bool,
}

impl Drop for State {
    /// `__destruct()`: closes the stream.
    fn drop(&mut self) {
        if let RawBody::Stream(stream) = &self.message {
            stream.close();
        }
    }
}

/// `RawMessage`: a message as bytes.
#[derive(Debug, Clone)]
pub struct RawMessage(Arc<Mutex<State>>);

/// Two raw messages are equal when they are the same object.
impl PartialEq for RawMessage {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// `toString()` and `toIterable()` of a stream: its bytes, from the start
/// when it can seek.
fn read(stream: &Stream) -> Result<Vec<u8>> {
    stream
        .read_all()
        .map_err(|_| Error::new(Class::Runtime, "Unable to read the raw message stream."))
}

impl RawMessage {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\RawMessage";

    /// `new RawMessage($message)`.
    pub fn new(message: impl Into<RawBody>) -> Self {
        Self(Arc::new(Mutex::new(State {
            message: message.into(),
            generator_closed: false,
        })))
    }

    /// `new RawMessage($generator)`.
    pub fn from_generator(generator: impl Iterator<Item = Vec<u8>> + Send + 'static) -> Self {
        Self::new(RawBody::Generator(Box::new(generator)))
    }

    /// `new RawMessage($array)`.
    pub fn from_chunks<T: Into<Vec<u8>>>(chunks: impl IntoIterator<Item = T>) -> Self {
        Self::new(RawBody::Chunks(
            chunks.into_iter().map(Into::into).collect(),
        ))
    }

    /// `clone $message`: a message of its own, with a copy of the stream.
    /// (`clone()` gives the same message.) A generator cannot be cloned in
    /// PHP; the two messages share it, so the same message comes back.
    pub fn cloned(&self) -> Result<Self> {
        let state = self.state();
        let failure = |what: &str| {
            Error::new(
                Class::Runtime,
                format!("Unable to {what} the raw message stream."),
            )
        };
        let message = match &state.message {
            RawBody::String(s) => RawBody::String(s.clone()),
            RawBody::Chunks(chunks) => RawBody::Chunks(chunks.clone()),
            RawBody::Generator(_) => return Ok(self.clone()),
            RawBody::Stream(stream) => {
                if stream.is_seekable() {
                    stream.rewind().map_err(|_| failure("rewind"))?;
                }
                let bytes = stream.read_rest().map_err(|_| failure("copy"))?;
                RawBody::Stream(Stream::memory(bytes))
            }
        };
        Ok(Self(Arc::new(Mutex::new(State {
            message,
            generator_closed: state.generator_closed,
        }))))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$message` as it is now (a generator that was read is a stream),
    /// for a caller that shows the object's state, such as a PHP view of
    /// it; `f` must not use this message.
    pub fn with_message<R>(&self, f: impl FnOnce(&RawBody) -> R) -> R {
        f(&self.state().message)
    }

    /// `$isGeneratorClosed`: whether `toIterable()` read a generator.
    pub fn is_generator_closed(&self) -> bool {
        self.state().generator_closed
    }

    /// `toString()`: a generator is read and kept as the string.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        let mut state = self.state();
        match &mut state.message {
            RawBody::String(s) => Ok(s.clone()),
            RawBody::Stream(stream) => read(stream),
            RawBody::Chunks(chunks) => Ok(chunks.concat()),
            RawBody::Generator(generator) => {
                let message: Vec<u8> = generator.by_ref().flatten().collect();
                state.message = RawBody::String(message.clone());
                Ok(message)
            }
        }
    }

    /// `toIterable()`: a stream from its start, in chunks; a generator
    /// once (then its chunks are kept as a stream, and a second call is a
    /// `LogicException`).
    pub fn to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        let mut state = self.state();
        if state.generator_closed {
            return Err(Error::new(
                Class::Logic,
                "Unable to send the email as its generator is already closed.",
            ));
        }
        match &mut state.message {
            RawBody::String(s) => Ok(vec![s.clone()]),
            RawBody::Stream(stream) => {
                let bytes = read(stream)?;
                Ok(bytes.chunks(READ_LENGTH).map(<[u8]>::to_vec).collect())
            }
            RawBody::Chunks(chunks) => Ok(chunks.clone()),
            RawBody::Generator(generator) => {
                let chunks: Vec<Vec<u8>> = generator.by_ref().collect();
                state.generator_closed = true;
                state.message = RawBody::Stream(Stream::memory(chunks.concat()));
                Ok(chunks)
            }
        }
    }

    /// `ensureValidity()`: nothing to check for a raw message.
    #[expect(
        clippy::unused_self,
        clippy::unnecessary_wraps,
        reason = "Message's checks override it"
    )]
    pub fn ensure_validity(&self) -> Result<()> {
        Ok(())
    }
}
