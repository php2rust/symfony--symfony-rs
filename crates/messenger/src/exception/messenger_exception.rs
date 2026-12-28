//! Messenger's exception classes that hold only a message, a code and a
//! previous exception (and the fields of `MessageDecodingFailedException`
//! and `RecoverableMessageHandlingException`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Exception/ClaimCheckNotFoundException.php Exception/ClaimCheckStorageException.php Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/InvalidMessageSignatureException.php Exception/LogicException.php Exception/MessageDecodingFailedException.php Exception/NoHandlerForMessageException.php Exception/NoSenderForMessageException.php Exception/RecoverableExceptionInterface.php Exception/RecoverableMessageHandlingException.php Exception/RejectRedeliveredMessageException.php Exception/RuntimeException.php Exception/StopWorkerException.php Exception/StopWorkerExceptionInterface.php Exception/TransportException.php Exception/UnrecoverableExceptionInterface.php Exception/UnrecoverableMessageHandlingException.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};
use symfony_error_handler::Throwable as FlattenThrowable;

use super::throwable::{Throwable, ThrowableInterface, builtin_is_a};
use crate::Envelope;

const NS: &str = "Symfony\\Component\\Messenger\\Exception\\";

/// The class of a [`MessengerException`].
#[derive(Debug, Clone, PartialEq)]
pub enum ExceptionClass {
    ClaimCheckNotFound,
    ClaimCheckStorage,
    InvalidArgument,
    InvalidMessageSignature,
    Logic,
    /// `encodedEnvelope`.
    MessageDecodingFailed(PhpArray),
    NoHandlerForMessage,
    NoSenderForMessage,
    /// `retryDelay` (milliseconds) and `forceRetry`.
    RecoverableMessageHandling {
        retry_delay: Option<i64>,
        force_retry: bool,
    },
    RejectRedeliveredMessage,
    Runtime,
    StopWorker,
    Transport,
    UnrecoverableMessageHandling,
}

impl ExceptionClass {
    /// The short class name.
    const fn short_name(&self) -> &'static str {
        match self {
            Self::ClaimCheckNotFound => "ClaimCheckNotFoundException",
            Self::ClaimCheckStorage => "ClaimCheckStorageException",
            Self::InvalidArgument => "InvalidArgumentException",
            Self::InvalidMessageSignature => "InvalidMessageSignatureException",
            Self::Logic => "LogicException",
            Self::MessageDecodingFailed(_) => "MessageDecodingFailedException",
            Self::NoHandlerForMessage => "NoHandlerForMessageException",
            Self::NoSenderForMessage => "NoSenderForMessageException",
            Self::RecoverableMessageHandling { .. } => "RecoverableMessageHandlingException",
            Self::RejectRedeliveredMessage => "RejectRedeliveredMessageException",
            Self::Runtime => "RuntimeException",
            Self::StopWorker => "StopWorkerException",
            Self::Transport => "TransportException",
            Self::UnrecoverableMessageHandling => "UnrecoverableMessageHandlingException",
        }
    }

    /// The messenger parent class (short name) and PHP's own parent.
    const fn parents(&self) -> (&'static [&'static str], &'static str) {
        match self {
            Self::InvalidArgument => (&[], "InvalidArgumentException"),
            Self::MessageDecodingFailed(_) => {
                (&["InvalidArgumentException"], "InvalidArgumentException")
            }
            Self::Logic => (&[], "LogicException"),
            Self::NoHandlerForMessage | Self::NoSenderForMessage => {
                (&["LogicException"], "LogicException")
            }
            Self::InvalidMessageSignature | Self::Runtime => (&[], "RuntimeException"),
            Self::ClaimCheckNotFound
            | Self::ClaimCheckStorage
            | Self::RecoverableMessageHandling { .. }
            | Self::RejectRedeliveredMessage
            | Self::StopWorker
            | Self::Transport
            | Self::UnrecoverableMessageHandling => (&["RuntimeException"], "RuntimeException"),
        }
    }

    /// The interfaces beyond `ExceptionInterface` (short names).
    const fn interfaces(&self) -> &'static [&'static str] {
        match self {
            Self::InvalidMessageSignature | Self::UnrecoverableMessageHandling => {
                &["UnrecoverableExceptionInterface"]
            }
            Self::RecoverableMessageHandling { .. } => &["RecoverableExceptionInterface"],
            Self::StopWorker => &["StopWorkerExceptionInterface"],
            _ => &[],
        }
    }

    /// The fully qualified class name.
    pub fn class(&self) -> String {
        self.fqcn().to_owned()
    }

    /// The fully qualified class name, as a `&'static str`.
    pub const fn fqcn(&self) -> &'static str {
        macro_rules! fqcn {
            ($short:literal) => {
                concat!("Symfony\\Component\\Messenger\\Exception\\", $short)
            };
        }
        match self {
            Self::ClaimCheckNotFound => fqcn!("ClaimCheckNotFoundException"),
            Self::ClaimCheckStorage => fqcn!("ClaimCheckStorageException"),
            Self::InvalidArgument => fqcn!("InvalidArgumentException"),
            Self::InvalidMessageSignature => fqcn!("InvalidMessageSignatureException"),
            Self::Logic => fqcn!("LogicException"),
            Self::MessageDecodingFailed(_) => fqcn!("MessageDecodingFailedException"),
            Self::NoHandlerForMessage => fqcn!("NoHandlerForMessageException"),
            Self::NoSenderForMessage => fqcn!("NoSenderForMessageException"),
            Self::RecoverableMessageHandling { .. } => {
                fqcn!("RecoverableMessageHandlingException")
            }
            Self::RejectRedeliveredMessage => fqcn!("RejectRedeliveredMessageException"),
            Self::Runtime => fqcn!("RuntimeException"),
            Self::StopWorker => fqcn!("StopWorkerException"),
            Self::Transport => fqcn!("TransportException"),
            Self::UnrecoverableMessageHandling => fqcn!("UnrecoverableMessageHandlingException"),
        }
    }

    /// The class named `fqcn` (a leading `\` is ignored), with empty
    /// fields: an exception object that came back without them (a
    /// command's error, for example).
    pub fn from_fqcn(fqcn: &str) -> Option<Self> {
        let short = fqcn.trim_start_matches('\\').strip_prefix(NS)?;
        Some(match short {
            "ClaimCheckNotFoundException" => Self::ClaimCheckNotFound,
            "ClaimCheckStorageException" => Self::ClaimCheckStorage,
            "InvalidArgumentException" => Self::InvalidArgument,
            "InvalidMessageSignatureException" => Self::InvalidMessageSignature,
            "LogicException" => Self::Logic,
            "MessageDecodingFailedException" => Self::MessageDecodingFailed(PhpArray::new()),
            "NoHandlerForMessageException" => Self::NoHandlerForMessage,
            "NoSenderForMessageException" => Self::NoSenderForMessage,
            "RecoverableMessageHandlingException" => Self::RecoverableMessageHandling {
                retry_delay: None,
                force_retry: false,
            },
            "RejectRedeliveredMessageException" => Self::RejectRedeliveredMessage,
            "RuntimeException" => Self::Runtime,
            "StopWorkerException" => Self::StopWorker,
            "TransportException" => Self::Transport,
            "UnrecoverableMessageHandlingException" => Self::UnrecoverableMessageHandling,
            _ => return None,
        })
    }

    /// `instanceof $class` for this class.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if let Some(short) = class.strip_prefix(NS) {
            let (parents, _) = self.parents();
            return short == self.short_name()
                || short == "ExceptionInterface"
                || parents.contains(&short)
                || self.interfaces().contains(&short);
        }
        builtin_is_a(self.parents().1, class)
    }
}

/// One of messenger's exceptions.
#[derive(Debug, Clone)]
pub struct MessengerException {
    pub class: ExceptionClass,
    pub message: PhpString,
    pub code: i64,
    pub previous: Option<Throwable>,
}

impl MessengerException {
    /// `new $class($message)`.
    pub fn new(class: ExceptionClass, message: impl Into<PhpString>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            previous: None,
        }
    }

    /// The same with `$code`.
    #[must_use]
    pub const fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// The same with `$previous`.
    #[must_use]
    pub fn with_previous(mut self, previous: Throwable) -> Self {
        self.previous = Some(previous);
        self
    }

    /// `MessageDecodingFailedException::wrap($encodedEnvelope, $message)`:
    /// an envelope around a new `MessageDecodingFailedException`.
    pub fn wrap_decoding_failure(
        encoded_envelope: PhpArray,
        message: impl Into<PhpString>,
    ) -> Envelope {
        let exception = Self::new(
            ExceptionClass::MessageDecodingFailed(encoded_envelope),
            message,
        );
        Envelope::new(Arc::new(exception), Vec::new())
    }

    /// `$encodedEnvelope` of a `MessageDecodingFailedException`.
    pub const fn encoded_envelope(&self) -> Option<&PhpArray> {
        match &self.class {
            ExceptionClass::MessageDecodingFailed(encoded) => Some(encoded),
            _ => None,
        }
    }

    /// `new ClaimCheckNotFoundException($id)`.
    pub fn claim_check_not_found(id: &str) -> Self {
        Self::new(
            ExceptionClass::ClaimCheckNotFound,
            format!("Claim check \"{id}\" was not found."),
        )
    }

    /// `new StopWorkerException()`: "Worker should stop.".
    pub fn stop_worker() -> Self {
        Self::new(ExceptionClass::StopWorker, "Worker should stop.")
    }

    /// The exception as a [`Throwable`].
    pub fn into_throwable(self) -> Throwable {
        Arc::new(self)
    }

    /// `forceRetry()`, for the classes that have it.
    pub const fn force_retry(&self) -> Option<bool> {
        match self.class {
            ExceptionClass::RecoverableMessageHandling { force_retry, .. } => Some(force_retry),
            _ => None,
        }
    }

    /// `getRetryDelay()` of a `RecoverableExceptionInterface`.
    pub const fn retry_delay(&self) -> Option<i64> {
        match self.class {
            ExceptionClass::RecoverableMessageHandling { retry_delay, .. } => retry_delay,
            _ => None,
        }
    }
}

impl From<MessengerException> for Throwable {
    fn from(exception: MessengerException) -> Self {
        exception.into_throwable()
    }
}

/// The exception as a message object: its class, and the properties of
/// `__serialize()` (`message`, `code`, and `encodedEnvelope` for a
/// `MessageDecodingFailedException`). PHP's own exception properties
/// (file, line, trace) have no Rust counterpart.
impl PhpObject for MessengerException {
    fn class(&self) -> &str {
        self.class.fqcn()
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("message", Value::String(self.message.clone()));
        properties.insert("code", Value::Int(self.code));
        if let Some(encoded) = self.encoded_envelope() {
            properties.insert("encodedEnvelope", Value::Array(encoded.clone()));
        }
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        self.class.is_a(class)
    }
}

impl ThrowableInterface for MessengerException {
    fn class(&self) -> String {
        self.class.class()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        Value::Int(self.code)
    }

    fn previous(&self) -> Option<Throwable> {
        self.previous.clone()
    }

    fn is_a(&self, class: &str) -> bool {
        self.class.is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for MessengerException {
    fn class(&self) -> String {
        self.class.class()
    }

    fn message(&self) -> PhpString {
        self.message.clone()
    }

    fn code(&self) -> Value {
        Value::Int(self.code)
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        self.previous
            .as_ref()
            .map(|p| Box::new(FlattenRef(p.as_flatten_throwable())) as Box<dyn FlattenThrowable>)
    }
}

/// A borrowed [`FlattenThrowable`], boxed for `getPrevious()`.
pub(crate) struct FlattenRef<'a>(pub(crate) &'a dyn FlattenThrowable);

impl FlattenThrowable for FlattenRef<'_> {
    fn class(&self) -> String {
        self.0.class()
    }

    fn message(&self) -> PhpString {
        self.0.message()
    }

    fn code(&self) -> Value {
        self.0.code()
    }

    fn file(&self) -> PhpString {
        self.0.file()
    }

    fn line(&self) -> i64 {
        self.0.line()
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        self.0.previous()
    }
}
