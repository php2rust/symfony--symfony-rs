//! The exceptions that wrap other exceptions: `HandlerFailedException`
//! (what `HandleMessageMiddleware` throws when handlers failed) and
//! `DelayedMessageHandlingException` (what `DispatchAfterCurrentBusMiddleware`
//! throws). Both carry an envelope (`EnvelopeAwareExceptionInterface`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Exception/HandlerFailedException.php Exception/DelayedMessageHandlingException.php Exception/WrappedExceptionsInterface.php Exception/WrappedExceptionsTrait.php Exception/EnvelopeAwareExceptionInterface.php Exception/EnvelopeAwareExceptionTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::numeric::int_cast;
use php2rs_compatibility_tools::value::{Key, PhpString, Value};
use symfony_error_handler::Throwable as FlattenThrowable;

use super::messenger_exception::{ExceptionClass, FlattenRef};
use super::throwable::{Throwable, ThrowableInterface, downcast};
use crate::Envelope;

const NS: &str = "Symfony\\Component\\Messenger\\Exception\\";

/// The wrapped exceptions, by key (the handler name, or a list index).
pub type WrappedList = Vec<(Key, Throwable)>;

/// `WrappedExceptionsInterface`.
pub trait WrappedExceptions: ThrowableInterface {
    /// The exceptions as the constructor got them.
    fn exceptions(&self) -> &[(Key, Throwable)];

    /// `getWrappedExceptions($class, $recursive)`.
    fn get_wrapped_exceptions(&self, class: Option<&str>, recursive: bool) -> WrappedList {
        recursively(class, recursive, self.exceptions())
    }
}

/// `$e instanceof WrappedExceptionsInterface`, as one.
pub fn wrapped_exceptions(throwable: &Throwable) -> Option<&dyn WrappedExceptions> {
    if let Some(e) = downcast::<HandlerFailedException>(throwable) {
        return Some(e);
    }
    downcast::<DelayedMessageHandlingException>(throwable).map(|e| e as &dyn WrappedExceptions)
}

/// `$e instanceof EnvelopeAwareExceptionInterface ? $e->getEnvelope() : null`.
pub fn envelope_of(throwable: &Throwable) -> Option<Envelope> {
    if let Some(e) = downcast::<HandlerFailedException>(throwable) {
        return Some(e.envelope.clone());
    }
    if let Some(e) = downcast::<DelayedMessageHandlingException>(throwable) {
        return e.envelope.clone();
    }
    validation_failed_envelope(throwable)
}

#[cfg(feature = "validator")]
fn validation_failed_envelope(throwable: &Throwable) -> Option<Envelope> {
    downcast::<super::ValidationFailedException>(throwable).and_then(|e| e.get_envelope().cloned())
}

#[cfg(not(feature = "validator"))]
const fn validation_failed_envelope(_throwable: &Throwable) -> Option<Envelope> {
    None
}

/// `getWrappedExceptionsRecursively()`: the parts joined as
/// `array_merge()` joins arrays.
fn recursively(
    class: Option<&str>,
    recursive: bool,
    exceptions: &[(Key, Throwable)],
) -> WrappedList {
    let mut unwrapped = WrappedList::new();
    for (key, exception) in exceptions {
        if recursive && let Some(wrapped) = wrapped_exceptions(exception) {
            let inner = recursively(
                class,
                recursive,
                &wrapped.get_wrapped_exceptions(None, false),
            );
            for (key, exception) in inner {
                array_merge_entry(&mut unwrapped, key, exception);
            }
            continue;
        }
        if class.is_some_and(|class| !class.is_empty() && !exception.is_a(class)) {
            continue;
        }
        array_merge_entry(&mut unwrapped, key.clone(), Arc::clone(exception));
    }
    unwrapped
}

/// One entry of `array_merge()`: an int key is renumbered, a string key
/// replaces the value of the same key in place.
fn array_merge_entry(into: &mut WrappedList, key: Key, exception: Throwable) {
    match key {
        Key::Int(_) => {
            let next = into
                .iter()
                .filter(|(key, _)| matches!(key, Key::Int(_)))
                .count();
            into.push((Key::Int(i64::try_from(next).unwrap_or(i64::MAX)), exception));
        }
        Key::Str(_) => match into.iter_mut().find(|(k, _)| *k == key) {
            Some((_, slot)) => *slot = exception,
            None => into.push((key, exception)),
        },
    }
}

/// `$e instanceof $class` for a messenger `RuntimeException` that wraps
/// exceptions and knows its envelope.
fn wrapper_is_a(own: &str, class: &str) -> bool {
    let class = class.trim_start_matches('\\');
    if let Some(short) = class.strip_prefix(NS) {
        return short == own
            || matches!(
                short,
                "RuntimeException"
                    | "ExceptionInterface"
                    | "WrappedExceptionsInterface"
                    | "EnvelopeAwareExceptionInterface"
            );
    }
    ExceptionClass::Runtime.is_a(class)
}

/// `HandlerFailedException`.
#[derive(Debug, Clone)]
pub struct HandlerFailedException {
    envelope: Envelope,
    exceptions: WrappedList,
    message: PhpString,
    code: i64,
}

impl HandlerFailedException {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Exception\\HandlerFailedException";

    /// `new HandlerFailedException($envelope, $exceptions)`: the keys are
    /// the handler names.
    ///
    /// # Panics
    ///
    /// When `exceptions` is empty: PHP fails there too (`current([])` is
    /// `false`, and `false->getMessage()` is an `Error`).
    pub fn new(envelope: Envelope, exceptions: WrappedList) -> Self {
        let Some((_, first)) = exceptions.first() else {
            panic!("HandlerFailedException needs an exception");
        };
        let mut message =
            format!("Handling \"{}\" failed: ", envelope.message_class()).into_bytes();
        if exceptions.len() > 1 {
            message.extend(
                format!("{} handlers failed. First failure is: ", exceptions.len()).bytes(),
            );
        }
        message.extend_from_slice(first.message().as_bytes());
        let message = PhpString::from(message);
        let code = int_cast(&first.code());
        Self {
            envelope,
            exceptions,
            message,
            code,
        }
    }

    /// The same with list keys (`[$e1, $e2]`).
    pub fn from_list(envelope: Envelope, exceptions: impl IntoIterator<Item = Throwable>) -> Self {
        Self::new(envelope, list(exceptions))
    }

    /// `getEnvelope()`.
    pub const fn get_envelope(&self) -> &Envelope {
        &self.envelope
    }

    /// The exception as a [`Throwable`].
    pub fn into_throwable(self) -> Throwable {
        Arc::new(self)
    }
}

/// `[$e1, $e2, ...]`.
fn list(exceptions: impl IntoIterator<Item = Throwable>) -> WrappedList {
    exceptions
        .into_iter()
        .zip(0..)
        .map(|(exception, index)| (Key::Int(index), exception))
        .collect()
}

impl WrappedExceptions for HandlerFailedException {
    fn exceptions(&self) -> &[(Key, Throwable)] {
        &self.exceptions
    }
}

impl ThrowableInterface for HandlerFailedException {
    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        Value::Int(self.code)
    }

    fn previous(&self) -> Option<Throwable> {
        self.exceptions.first().map(|(_, e)| Arc::clone(e))
    }

    fn is_a(&self, class: &str) -> bool {
        wrapper_is_a("HandlerFailedException", class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for HandlerFailedException {
    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        Value::Int(self.code)
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        self.exceptions.first().map(|(_, e)| {
            Box::new(FlattenRef(e.as_flatten_throwable())) as Box<dyn FlattenThrowable>
        })
    }
}

/// `DelayedMessageHandlingException`.
#[derive(Debug, Clone)]
pub struct DelayedMessageHandlingException {
    envelope: Option<Envelope>,
    exceptions: WrappedList,
    message: PhpString,
}

impl DelayedMessageHandlingException {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Exception\\DelayedMessageHandlingException";

    /// `new DelayedMessageHandlingException($exceptions, $envelope)`.
    ///
    /// # Panics
    ///
    /// When `exceptions` is empty (PHP fails there too).
    pub fn new(exceptions: WrappedList, envelope: Option<Envelope>) -> Self {
        assert!(
            !exceptions.is_empty(),
            "DelayedMessageHandlingException needs an exception"
        );
        let mut messages = Vec::new();
        for (index, (_, e)) in exceptions.iter().enumerate() {
            if index > 0 {
                messages.extend_from_slice(b", \n");
            }
            messages.extend_from_slice(e.class().as_bytes());
            messages.extend_from_slice(b": ");
            messages.extend_from_slice(e.message().as_bytes());
        }
        let mut message = if exceptions.len() == 1 {
            b"A delayed message handler threw an exception: \n\n".to_vec()
        } else {
            b"Some delayed message handlers threw an exception: \n\n".to_vec()
        };
        message.extend(messages);
        let message = PhpString::from(message);
        Self {
            envelope,
            exceptions,
            message,
        }
    }

    /// The same with list keys.
    pub fn from_list(
        exceptions: impl IntoIterator<Item = Throwable>,
        envelope: Option<Envelope>,
    ) -> Self {
        Self::new(list(exceptions), envelope)
    }

    /// `getEnvelope()`.
    pub const fn get_envelope(&self) -> Option<&Envelope> {
        self.envelope.as_ref()
    }

    /// The exception as a [`Throwable`].
    pub fn into_throwable(self) -> Throwable {
        Arc::new(self)
    }
}

impl WrappedExceptions for DelayedMessageHandlingException {
    fn exceptions(&self) -> &[(Key, Throwable)] {
        &self.exceptions
    }
}

impl ThrowableInterface for DelayedMessageHandlingException {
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
        wrapper_is_a("DelayedMessageHandlingException", class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for DelayedMessageHandlingException {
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
