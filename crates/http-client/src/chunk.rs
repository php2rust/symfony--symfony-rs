//! Port of the chunks of symfony/http-client: `DataChunk`, `FirstChunk`,
//! `LastChunk`, `InformationalChunk` and `ErrorChunk`.
//!
//! An [`ErrorChunk`] throws from every method but `getOffset()` and
//! `getError()`, and records that it did: the event loop throws its error
//! itself when the consumer did not look at it (PHP does it in the
//! chunk's destructor).
//!
//! Upstream: symfony/http-client Chunk/DataChunk.php Chunk/FirstChunk.php Chunk/LastChunk.php Chunk/InformationalChunk.php Chunk/ErrorChunk.php

use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, PhpString};

use crate::contracts::ChunkInterface;
use crate::exception::{Exception, Result};

pub mod server_sent_event;

pub use server_sent_event::ServerSentEvent;

/// What a [`DataChunk`] is: `DataChunk`, or one of its subclasses.
#[derive(Debug, Clone, PartialEq)]
pub enum DataKind {
    /// `DataChunk`.
    Data,
    /// `FirstChunk`: the headers arrived.
    First,
    /// `LastChunk`: the body is complete.
    Last,
    /// `InformationalChunk`: a 1xx status and its headers.
    Informational(i64, PhpArray),
}

/// `DataChunk` and its subclasses `FirstChunk`, `LastChunk` and
/// `InformationalChunk`.
#[derive(Debug, Clone, PartialEq)]
pub struct DataChunk {
    kind: DataKind,
    offset: i64,
    content: PhpString,
}

impl DataChunk {
    /// `new DataChunk($offset, $content)`.
    pub fn new(offset: i64, content: impl Into<PhpString>) -> Self {
        Self {
            kind: DataKind::Data,
            offset,
            content: content.into(),
        }
    }

    /// `new FirstChunk($offset, $content)`.
    pub fn first(offset: i64) -> Self {
        Self {
            kind: DataKind::First,
            ..Self::new(offset, "")
        }
    }

    /// `new LastChunk($offset)`.
    pub fn last(offset: i64) -> Self {
        Self {
            kind: DataKind::Last,
            ..Self::new(offset, "")
        }
    }

    /// `new InformationalChunk($statusCode, $headers)`.
    pub fn informational(status_code: i64, headers: PhpArray) -> Self {
        Self {
            kind: DataKind::Informational(status_code, headers),
            ..Self::new(0, "")
        }
    }

    /// Which class the chunk is.
    pub const fn kind(&self) -> &DataKind {
        &self.kind
    }
}

impl ChunkInterface for DataChunk {
    fn is_timeout(&self) -> Result<bool> {
        Ok(false)
    }

    fn is_first(&self) -> Result<bool> {
        Ok(self.kind == DataKind::First)
    }

    fn is_last(&self) -> Result<bool> {
        Ok(self.kind == DataKind::Last)
    }

    fn get_informational_status(&self) -> Result<Option<(i64, PhpArray)>> {
        Ok(match &self.kind {
            DataKind::Informational(code, headers) => Some((*code, headers.clone())),
            _ => None,
        })
    }

    fn get_content(&self) -> Result<PhpString> {
        Ok(self.content.clone())
    }

    fn get_offset(&self) -> i64 {
        self.offset
    }

    fn get_error(&self) -> Option<PhpString> {
        None
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `ErrorChunk`: a timeout (a message) or a transport error.
#[derive(Debug)]
pub struct ErrorChunk {
    did_throw: AtomicBool,
    offset: i64,
    error_message: PhpString,
    error: Option<Exception>,
}

impl ErrorChunk {
    /// `new ErrorChunk($offset, $message)`: an idle timeout.
    pub fn timeout(offset: i64, message: impl Into<PhpString>) -> Self {
        Self {
            did_throw: AtomicBool::new(false),
            offset,
            error_message: message.into(),
            error: None,
        }
    }

    /// `new ErrorChunk($offset, $error)`.
    pub fn error(offset: i64, error: Exception) -> Self {
        Self {
            did_throw: AtomicBool::new(false),
            offset,
            error_message: error.message().clone(),
            error: Some(error),
        }
    }

    /// What the chunk's methods throw: a `TransportException` wrapping the
    /// error, or a `TimeoutException`.
    pub fn exception(&self) -> Exception {
        match &self.error {
            Some(error) => {
                Exception::transport(self.error_message.clone()).with_previous(error.clone())
            }
            None => Exception::timeout(self.error_message.clone()),
        }
    }

    fn throw<T>(&self) -> Result<T> {
        self.did_throw.store(true, Ordering::Relaxed);
        Err(self.exception())
    }

    /// `didThrow($didThrow)`: whether a method threw; `Some` sets it and
    /// returns the old value negated when it changes, as PHP does.
    pub fn did_throw(&self, did_throw: Option<bool>) -> bool {
        let current = self.did_throw.load(Ordering::Relaxed);
        match did_throw {
            Some(new) if new != current => {
                self.did_throw.store(new, Ordering::Relaxed);
                !new
            }
            _ => current,
        }
    }
}

impl ChunkInterface for ErrorChunk {
    fn is_timeout(&self) -> Result<bool> {
        self.did_throw.store(true, Ordering::Relaxed);
        if self.error.is_some() {
            return Err(self.exception());
        }
        Ok(true)
    }

    fn is_first(&self) -> Result<bool> {
        self.throw()
    }

    fn is_last(&self) -> Result<bool> {
        self.throw()
    }

    fn get_informational_status(&self) -> Result<Option<(i64, PhpArray)>> {
        self.throw()
    }

    fn get_content(&self) -> Result<PhpString> {
        self.throw()
    }

    fn get_offset(&self) -> i64 {
        self.offset
    }

    fn get_error(&self) -> Option<PhpString> {
        Some(self.error_message.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
