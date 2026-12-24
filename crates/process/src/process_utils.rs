//! Port of Symfony\Component\Process\ProcessUtils.php: the check of a
//! process input. The input itself is [`Input`]: a string, a stream
//! resource, a reader (PHP's `STDIN`), or an iterator (a generator, an
//! `InputStream`, another process's output).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process ProcessUtils.php

use std::fmt;
use std::io::Read;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::stream::Resource;

use crate::exception::{Error, Result};
use crate::input_stream::InputStream;
use crate::process::{ITER_SKIP_ERR, Process};

/// The values an iterator input yields: strings and other scalars, and
/// stream resources.
pub type InputIterator = Box<dyn Iterator<Item = Result<Value>> + Send>;

/// A process input, as `ProcessUtils::validateInput()` returns it.
#[derive(Clone)]
pub enum Input {
    /// A string (scalars are cast to strings).
    Text(Vec<u8>),
    /// A stream resource (`fopen()`).
    Stream(Resource),
    /// A stream PHP's functions do not open here, such as `STDIN`: copied
    /// to the process's input as it is read.
    Reader(Arc<Mutex<Option<Box<dyn Read + Send>>>>),
    /// An `\Iterator` or `\Traversable`: its values are written one by one.
    Iterator {
        iterator: Arc<Mutex<InputIterator>>,
        /// `get_debug_type()` of the iterator, for the error about a value
        /// of the wrong type.
        debug_type: String,
    },
}

impl Input {
    /// An iterator input (a PHP generator: `get_debug_type()` gives
    /// `Generator`).
    pub fn generator(iterator: impl Iterator<Item = Result<Value>> + Send + 'static) -> Self {
        Self::iterator(iterator, "Generator")
    }

    /// An iterator input of the given PHP class.
    pub fn iterator(
        iterator: impl Iterator<Item = Result<Value>> + Send + 'static,
        debug_type: impl Into<String>,
    ) -> Self {
        Self::Iterator {
            iterator: Arc::new(Mutex::new(Box::new(iterator))),
            debug_type: debug_type.into(),
        }
    }

    /// A reader input (PHP's `STDIN` and other streams that are not
    /// `php_value` resources).
    pub fn reader(reader: impl Read + Send + 'static) -> Self {
        Self::Reader(Arc::new(Mutex::new(Some(Box::new(reader)))))
    }

    /// The string input, if it is one.
    pub fn as_text(&self) -> Option<&[u8]> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

impl fmt::Debug for Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => f
                .debug_tuple("Text")
                .field(&String::from_utf8_lossy(text))
                .finish(),
            Self::Stream(resource) => f.debug_tuple("Stream").field(resource).finish(),
            Self::Reader(_) => f.write_str("Reader"),
            Self::Iterator { debug_type, .. } => f
                .debug_struct("Iterator")
                .field("debug_type", debug_type)
                .finish(),
        }
    }
}

impl From<&str> for Input {
    fn from(text: &str) -> Self {
        Self::Text(text.as_bytes().to_vec())
    }
}

impl From<String> for Input {
    fn from(text: String) -> Self {
        Self::Text(text.into_bytes())
    }
}

impl From<Resource> for Input {
    fn from(resource: Resource) -> Self {
        Self::Stream(resource)
    }
}

impl From<InputStream> for Input {
    /// `$input instanceof \Traversable`: an `InputStream` is an
    /// `IteratorAggregate`, read through its generator.
    fn from(stream: InputStream) -> Self {
        Self::iterator(stream.get_iterator(), "IteratorIterator")
    }
}

impl From<Process> for Input {
    /// `$input->getIterator($input::ITER_SKIP_ERR)`: what the other
    /// process writes to its standard output.
    fn from(process: Process) -> Self {
        let iterator = process
            .get_iterator(ITER_SKIP_ERR)
            .map(|item| item.map(|(_, data)| Value::string(data)));
        Self::generator(iterator)
    }
}

/// `ProcessUtils::validateInput($caller, $input)` for a PHP value: `null`
/// stays `None`, a stream resource stays a stream, a scalar becomes a
/// string; anything else is refused.
pub fn validate_input(caller: &str, input: &Value) -> Result<Option<Input>> {
    match input {
        Value::Null => Ok(None),
        Value::Resource(resource) => Ok(Some(Input::Stream(resource.clone()))),
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            Ok(Some(Input::Text(
                input
                    .to_php_string()
                    .map_or_default(|s| s.as_bytes().to_vec()),
            )))
        }
        Value::Array(_) | Value::Object(_) => Err(Error::invalid_argument(format!(
            "\"{caller}\" only accepts strings, Traversable objects or stream resources."
        ))),
    }
}
