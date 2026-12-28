//! The exceptions of symfony/semaphore, and the other exceptions a store
//! or a semaphore passes through (`\RuntimeException`, symfony/lock's
//! exceptions, ...).
//!
//! An [`Exception`] is a handle: clones are the same PHP object, so a test
//! can check identity with [`Exception::same`].
//!
//! Upstream: symfony/semaphore Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/RuntimeException.php Exception/SemaphoreAcquiringException.php Exception/SemaphoreExpiredException.php Exception/SemaphoreReleasingException.php Exception/SemaphoreStorageException.php Exception/UnserializableKeyException.php

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;

use crate::key::Key;

/// `Symfony\Component\Semaphore\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Semaphore\\Exception\\ExceptionInterface";

/// The class of an [`Exception`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExceptionClass {
    /// `Exception\InvalidArgumentException` (an `\InvalidArgumentException`).
    InvalidArgument,
    /// `Exception\RuntimeException` (a `\RuntimeException`).
    Runtime,
    /// `Exception\SemaphoreAcquiringException` (a `\RuntimeException`).
    SemaphoreAcquiring,
    /// `Exception\SemaphoreExpiredException` (a `\RuntimeException`).
    SemaphoreExpired,
    /// `Exception\SemaphoreReleasingException` (a `\RuntimeException`).
    SemaphoreReleasing,
    /// `Exception\SemaphoreStorageException` (a `\RuntimeException`).
    SemaphoreStorage,
    /// `Exception\UnserializableKeyException` (a `\RuntimeException`).
    UnserializableKey,
    /// Any other class, by its full name with its parents and interfaces
    /// (`\RuntimeException`, `\TypeError`, symfony/lock's exceptions).
    Other {
        /// The class name.
        class: Cow<'static, str>,
        /// The parent classes and interfaces, as `instanceof` sees them.
        parents: Vec<Cow<'static, str>>,
    },
}

impl ExceptionClass {
    /// The full class name, as `$e::class` gives it.
    pub fn name(&self) -> &str {
        match self {
            Self::InvalidArgument => {
                "Symfony\\Component\\Semaphore\\Exception\\InvalidArgumentException"
            }
            Self::Runtime => "Symfony\\Component\\Semaphore\\Exception\\RuntimeException",
            Self::SemaphoreAcquiring => {
                "Symfony\\Component\\Semaphore\\Exception\\SemaphoreAcquiringException"
            }
            Self::SemaphoreExpired => {
                "Symfony\\Component\\Semaphore\\Exception\\SemaphoreExpiredException"
            }
            Self::SemaphoreReleasing => {
                "Symfony\\Component\\Semaphore\\Exception\\SemaphoreReleasingException"
            }
            Self::SemaphoreStorage => {
                "Symfony\\Component\\Semaphore\\Exception\\SemaphoreStorageException"
            }
            Self::UnserializableKey => {
                "Symfony\\Component\\Semaphore\\Exception\\UnserializableKeyException"
            }
            Self::Other { class, .. } => class,
        }
    }

    /// The parent classes and interfaces, nearest first.
    pub fn parents(&self) -> Vec<&str> {
        match self {
            Self::InvalidArgument => vec![
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Runtime
            | Self::SemaphoreAcquiring
            | Self::SemaphoreExpired
            | Self::SemaphoreReleasing
            | Self::SemaphoreStorage
            | Self::UnserializableKey => vec![
                EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
            Self::Other { parents, .. } => parents.iter().map(AsRef::as_ref).collect(),
        }
    }

    /// `new \RuntimeException(...)`'s class.
    pub fn runtime() -> Self {
        Self::Other {
            class: Cow::Borrowed("RuntimeException"),
            parents: vec![Cow::Borrowed("Exception"), Cow::Borrowed("Throwable")],
        }
    }

    /// `new \BadMethodCallException(...)`'s class.
    pub fn bad_method_call() -> Self {
        Self::Other {
            class: Cow::Borrowed("BadMethodCallException"),
            parents: vec![
                Cow::Borrowed("BadFunctionCallException"),
                Cow::Borrowed("LogicException"),
                Cow::Borrowed("Exception"),
                Cow::Borrowed("Throwable"),
            ],
        }
    }

    /// `\TypeError`'s class.
    pub fn type_error() -> Self {
        Self::Other {
            class: Cow::Borrowed("TypeError"),
            parents: vec![Cow::Borrowed("Error"), Cow::Borrowed("Throwable")],
        }
    }
}

#[derive(Debug)]
struct Inner {
    class: ExceptionClass,
    message: String,
    code: i64,
    previous: Option<Exception>,
}

/// A thrown exception. Clones are the same object.
#[derive(Clone)]
pub struct Exception(Arc<Inner>);

impl Exception {
    /// `new $class($message, $code, $previous)`.
    pub fn with(
        class: ExceptionClass,
        message: impl Into<String>,
        code: i64,
        previous: Option<Self>,
    ) -> Self {
        Self(Arc::new(Inner {
            class,
            message: message.into(),
            code,
            previous,
        }))
    }

    /// `new $class($message)`.
    pub fn new(class: ExceptionClass, message: impl Into<String>) -> Self {
        Self::with(class, message, 0, None)
    }

    /// `new InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(ExceptionClass::InvalidArgument, message)
    }

    /// `new \RuntimeException($message)`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(ExceptionClass::runtime(), message)
    }

    /// `new SemaphoreAcquiringException($key, $message)`.
    pub fn acquiring(key: &Key, message: &str) -> Self {
        Self::new(
            ExceptionClass::SemaphoreAcquiring,
            format!("The semaphore \"{key}\" could not be acquired: {message}."),
        )
    }

    /// `new SemaphoreExpiredException($key, $message, $previous)`.
    pub fn expired(key: &Key, message: &str, previous: Option<Self>) -> Self {
        Self::with(
            ExceptionClass::SemaphoreExpired,
            format!("The semaphore \"{key}\" has expired: {message}."),
            0,
            previous,
        )
    }

    /// `new SemaphoreReleasingException($key, $message)`.
    pub fn releasing(key: &Key, message: &str) -> Self {
        Self::new(
            ExceptionClass::SemaphoreReleasing,
            format!("The semaphore \"{key}\" could not be released: {message}."),
        )
    }

    /// `new SemaphoreStorageException($message)`.
    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(ExceptionClass::SemaphoreStorage, message)
    }

    /// `$e::class`.
    pub fn class(&self) -> &ExceptionClass {
        &self.0.class
    }

    /// `$e::class` as a name.
    pub fn class_name(&self) -> &str {
        self.0.class.name()
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.0.message
    }

    /// `getCode()`.
    pub fn code(&self) -> i64 {
        self.0.code
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Self> {
        self.0.previous.as_ref()
    }

    /// `$e instanceof $class` (a leading `\` is ignored, case is not, as
    /// PHP's class names compare).
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class_name().eq_ignore_ascii_case(class)
            || self
                .0
                .class
                .parents()
                .iter()
                .any(|parent| parent.eq_ignore_ascii_case(class))
    }

    /// `catch (\Exception)`: every exception but an `\Error`.
    pub fn is_exception(&self) -> bool {
        self.is_a("Exception")
    }

    /// `$a === $b`: the same exception object.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The exception as php-value's [`Thrown`], with its chain.
    pub fn to_thrown(&self) -> Thrown {
        let mut thrown = Thrown::new(self.class_name(), self.message(), self.code());
        thrown.previous = self
            .previous()
            .map(|previous| Box::new(previous.to_thrown()));
        thrown
    }
}

/// A symfony/lock exception, as it goes through a `LockStore`.
#[cfg(feature = "lock")]
impl From<&symfony_lock::Exception> for Exception {
    fn from(e: &symfony_lock::Exception) -> Self {
        let class = e.class();
        Self::with(
            ExceptionClass::Other {
                class: Cow::Owned(class.name().to_owned()),
                parents: class
                    .parents()
                    .into_iter()
                    .map(|parent| Cow::Owned(parent.to_owned()))
                    .collect(),
            },
            e.message(),
            e.code(),
            e.previous().map(Self::from),
        )
    }
}

impl fmt::Debug for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exception")
            .field("class", &self.class_name())
            .field("message", &self.message())
            .field("code", &self.code())
            .field("previous", &self.previous())
            .finish()
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Exception {}

/// `Result` with a thrown [`Exception`].
pub type Result<T> = std::result::Result<T, Exception>;
