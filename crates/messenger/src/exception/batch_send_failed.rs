//! Port of Symfony\Component\Messenger\Exception\BatchSendFailedException.php:
//! tells which messages of a batch were sent when some could not be.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Exception/BatchSendFailedException.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpString};
use symfony_error_handler::Throwable as FlattenThrowable;

use super::{ExceptionClass, FlattenRef, Throwable, ThrowableInterface, WrappedList};
use crate::Envelope;

const NS: &str = "Symfony\\Component\\Messenger\\Exception\\";

/// `BatchSendFailedException`.
#[derive(Debug, Clone)]
pub struct BatchSendFailedException {
    envelopes: Vec<(Key, Envelope)>,
    exceptions: WrappedList,
    message: PhpString,
}

impl BatchSendFailedException {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Exception\\BatchSendFailedException";

    /// `new BatchSendFailedException($envelopes, $exceptions)`: the
    /// envelopes that did not fail, and the exceptions of the other ones,
    /// by their key in the batch.
    ///
    /// # Panics
    ///
    /// When `exceptions` is empty (PHP fails there too).
    pub fn new(envelopes: Vec<(Key, Envelope)>, exceptions: WrappedList) -> Self {
        let Some((_, first)) = exceptions.first() else {
            panic!("BatchSendFailedException needs an exception");
        };
        let count = exceptions.len();
        let mut message = format!(
            "Sending {count} message{} of the batch failed: ",
            if count == 1 { "" } else { "s" }
        )
        .into_bytes();
        message.extend_from_slice(first.message().as_bytes());
        Self {
            message: PhpString::from(message),
            envelopes,
            exceptions,
        }
    }

    /// `getEnvelopes()`.
    pub fn get_envelopes(&self) -> &[(Key, Envelope)] {
        &self.envelopes
    }

    /// `getExceptions()`.
    pub fn get_exceptions(&self) -> &[(Key, Throwable)] {
        &self.exceptions
    }

    /// The exception as a [`Throwable`].
    pub fn into_throwable(self) -> Throwable {
        Arc::new(self)
    }
}

impl ThrowableInterface for BatchSendFailedException {
    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn previous(&self) -> Option<Throwable> {
        self.exceptions.first().map(|(_, e)| Arc::clone(e))
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.strip_prefix(NS).map_or_else(
            || ExceptionClass::Runtime.is_a(class),
            |short| {
                matches!(
                    short,
                    "BatchSendFailedException" | "RuntimeException" | "ExceptionInterface"
                )
            },
        )
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for BatchSendFailedException {
    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        self.exceptions.first().map(|(_, e)| {
            Box::new(FlattenRef(e.as_flatten_throwable())) as Box<dyn FlattenThrowable>
        })
    }
}
