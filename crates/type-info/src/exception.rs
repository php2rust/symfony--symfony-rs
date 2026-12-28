//! Port of Symfony\Component\TypeInfo\Exception\ExceptionInterface.php
//! and the exception classes that implement it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/type-info Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/RuntimeException.php Exception/UnsupportedException.php

use std::{error, fmt};

use php2rs_compatibility_tools::value::Thrown;

/// The exceptions of the component (`ExceptionInterface`), plus what
/// user code threw while a value was inspected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exception {
    /// `InvalidArgumentException`.
    InvalidArgument(String),
    /// `LogicException`.
    Logic(String),
    /// `RuntimeException`.
    Runtime(String),
    /// `UnsupportedException`: a resolver cannot resolve its subject.
    Unsupported(Unsupported),
    /// PHP's `TypeError` for an argument of the wrong class, where Rust
    /// takes any [`crate::Type`] (`GenericType::__construct()` takes a
    /// `BuiltinType|ObjectType`).
    TypeError(String),
    /// What user code threw (a `getIterator()`, an `offsetGet()`), passed
    /// through as PHP passes it.
    Thrown(Thrown),
}

/// `UnsupportedException`: its message, the subject it was thrown for
/// and the exception it wraps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    pub message: String,
    /// `$subject`, as `get_debug_type()` names it.
    pub subject: String,
    pub previous: Option<Box<Exception>>,
}

impl Exception {
    pub(crate) fn invalid_argument(message: impl Into<String>) -> Self {
        Self::InvalidArgument(message.into())
    }

    /// `new UnsupportedException($message, $subject, previous: $previous)`.
    pub fn unsupported(
        message: impl Into<String>,
        subject: impl Into<String>,
        previous: Option<Self>,
    ) -> Self {
        Self::Unsupported(Unsupported {
            message: message.into(),
            subject: subject.into(),
            previous: previous.map(Box::new),
        })
    }

    /// The PHP class of the exception.
    pub fn class(&self) -> &str {
        match self {
            Self::InvalidArgument(_) => {
                "Symfony\\Component\\TypeInfo\\Exception\\InvalidArgumentException"
            }
            Self::Logic(_) => "Symfony\\Component\\TypeInfo\\Exception\\LogicException",
            Self::Runtime(_) => "Symfony\\Component\\TypeInfo\\Exception\\RuntimeException",
            Self::Unsupported(_) => "Symfony\\Component\\TypeInfo\\Exception\\UnsupportedException",
            Self::TypeError(_) => "TypeError",
            Self::Thrown(thrown) => &thrown.class,
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> String {
        match self {
            Self::InvalidArgument(message)
            | Self::Logic(message)
            | Self::Runtime(message)
            | Self::TypeError(message) => message.clone(),
            Self::Unsupported(unsupported) => unsupported.message.clone(),
            Self::Thrown(thrown) => String::from_utf8_lossy(thrown.message.as_bytes()).into_owned(),
        }
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Self> {
        match self {
            Self::Unsupported(unsupported) => unsupported.previous.as_deref(),
            _ => None,
        }
    }

    /// `$e instanceof ExceptionInterface`.
    pub const fn is_type_info_exception(&self) -> bool {
        !matches!(self, Self::TypeError(_) | Self::Thrown(_))
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message())
    }
}

impl error::Error for Exception {}

impl From<Thrown> for Exception {
    fn from(thrown: Thrown) -> Self {
        Self::Thrown(thrown)
    }
}

impl From<Exception> for Thrown {
    fn from(exception: Exception) -> Self {
        if let Exception::Thrown(thrown) = exception {
            return thrown;
        }
        let mut thrown = Self::new(exception.class(), exception.message(), 0);
        if let Exception::Unsupported(unsupported) = exception {
            thrown.previous = unsupported.previous.map(|e| Box::new(Self::from(*e)));
        }
        thrown
    }
}
