//! The exceptions of symfony/lock, and the other exceptions a store or a
//! lock can throw (`\RuntimeException`, `\BadMethodCallException`, ...).
//!
//! An [`Exception`] is a handle: clones are the same PHP object, so a test
//! can check identity (`assertSame($previous, $e->getPrevious())`) with
//! [`Exception::same`].
//!
//! Upstream: symfony/lock Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/InvalidTtlException.php Exception/LockAcquiringException.php Exception/LockConflictedException.php Exception/LockExpiredException.php Exception/LockReleasingException.php Exception/LockStorageException.php Exception/UnserializableKeyException.php

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;

/// `Symfony\Component\Lock\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str = "Symfony\\Component\\Lock\\Exception\\ExceptionInterface";

/// The class of an [`Exception`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExceptionClass {
    /// `Exception\InvalidArgumentException` (an `\InvalidArgumentException`).
    InvalidArgument,
    /// `Exception\InvalidTtlException` (an `Exception\InvalidArgumentException`).
    InvalidTtl,
    /// `Exception\LockAcquiringException` (a `\RuntimeException`).
    LockAcquiring,
    /// `Exception\LockConflictedException` (a `\RuntimeException`).
    LockConflicted,
    /// `Exception\LockExpiredException` (a `\RuntimeException`).
    LockExpired,
    /// `Exception\LockReleasingException` (a `\RuntimeException`).
    LockReleasing,
    /// `Exception\LockStorageException` (a `\RuntimeException`).
    LockStorage,
    /// `Exception\UnserializableKeyException` (a `\RuntimeException`).
    UnserializableKey,
    /// Any other exception class, by its full name with its parents and
    /// interfaces (`\RuntimeException`, `\Exception`, a store's own).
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
                "Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"
            }
            Self::InvalidTtl => "Symfony\\Component\\Lock\\Exception\\InvalidTtlException",
            Self::LockAcquiring => "Symfony\\Component\\Lock\\Exception\\LockAcquiringException",
            Self::LockConflicted => "Symfony\\Component\\Lock\\Exception\\LockConflictedException",
            Self::LockExpired => "Symfony\\Component\\Lock\\Exception\\LockExpiredException",
            Self::LockReleasing => "Symfony\\Component\\Lock\\Exception\\LockReleasingException",
            Self::LockStorage => "Symfony\\Component\\Lock\\Exception\\LockStorageException",
            Self::UnserializableKey => {
                "Symfony\\Component\\Lock\\Exception\\UnserializableKeyException"
            }
            Self::Other { class, .. } => class,
        }
    }

    /// The parent classes and interfaces, nearest first.
    pub fn parents(&self) -> Vec<&str> {
        const RUNTIME: [&str; 4] = [
            EXCEPTION_INTERFACE,
            "RuntimeException",
            "Exception",
            "Throwable",
        ];
        match self {
            Self::InvalidArgument => vec![
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::InvalidTtl => vec![
                "Symfony\\Component\\Lock\\Exception\\InvalidArgumentException",
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::LockAcquiring
            | Self::LockConflicted
            | Self::LockExpired
            | Self::LockReleasing
            | Self::LockStorage
            | Self::UnserializableKey => RUNTIME.to_vec(),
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

    /// `new \Exception(...)`'s class.
    pub fn exception() -> Self {
        Self::Other {
            class: Cow::Borrowed("Exception"),
            parents: vec![Cow::Borrowed("Throwable")],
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

    /// `new \LogicException(...)`'s class.
    pub fn logic() -> Self {
        Self::Other {
            class: Cow::Borrowed("LogicException"),
            parents: vec![Cow::Borrowed("Exception"), Cow::Borrowed("Throwable")],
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

    /// `new LockConflictedException()` (an empty message).
    pub fn conflicted() -> Self {
        Self::new(ExceptionClass::LockConflicted, "")
    }

    /// `new InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(ExceptionClass::InvalidArgument, message)
    }

    /// `new \RuntimeException($message)`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(ExceptionClass::runtime(), message)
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

    /// `catch (LockConflictedException)`.
    pub fn is_conflicted(&self) -> bool {
        self.is_a(ExceptionClass::LockConflicted.name())
    }

    /// `catch (LockReleasingException)`.
    pub fn is_releasing(&self) -> bool {
        self.is_a(ExceptionClass::LockReleasing.name())
    }

    /// `catch (\Exception)`: every exception but an `\Error`.
    pub fn is_exception(&self) -> bool {
        self.is_a("Exception")
    }

    /// `$a === $b`: the same exception object.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The exception as php-value's [`Thrown`] (what `unserialize()`'s
    /// constructors throw), with its chain.
    pub fn to_thrown(&self) -> Thrown {
        let mut thrown = Thrown::new(self.class_name(), self.message(), self.code());
        thrown.previous = self
            .previous()
            .map(|previous| Box::new(previous.to_thrown()));
        thrown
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
