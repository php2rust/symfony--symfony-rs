//! Port of Symfony\Component\JsonSchema\Exception\*.php: the exceptions of
//! the component, and those of the components it calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-schema Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

/// What the generator and its extensions throw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `InvalidArgumentException`, with the `TypeInfo` exception it wraps.
    InvalidArgument {
        message: String,
        previous: Option<symfony_type_info::Exception>,
    },
    /// `LogicException`.
    Logic(String),
    /// Any other exception: of an extractor, a mapping, or an extension.
    Php(Thrown),
}

/// A result with this crate's [`Error`].
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// `ExceptionInterface::class`, which both exceptions implement.
    pub const EXCEPTION_INTERFACE: &'static str =
        "Symfony\\Component\\JsonSchema\\Exception\\ExceptionInterface";

    /// `new InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::InvalidArgument {
            message: message.into(),
            previous: None,
        }
    }

    /// `$e::class`.
    pub fn class(&self) -> &str {
        match self {
            Self::InvalidArgument { .. } => {
                "Symfony\\Component\\JsonSchema\\Exception\\InvalidArgumentException"
            }
            Self::Logic(_) => "Symfony\\Component\\JsonSchema\\Exception\\LogicException",
            Self::Php(thrown) => &thrown.class,
        }
    }

    /// `$e->getMessage()`.
    pub fn message(&self) -> String {
        match self {
            Self::InvalidArgument { message, .. } | Self::Logic(message) => message.clone(),
            Self::Php(thrown) => thrown.message.to_string_lossy().into_owned(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message())
    }
}

impl std::error::Error for Error {}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::Php(thrown)
    }
}

/// The exception as a PHP value, for callers that pass exceptions on.
impl From<Error> for Thrown {
    fn from(error: Error) -> Self {
        let (class, message) = (error.class().to_owned(), error.message());
        match error {
            Error::Php(thrown) => thrown,
            Error::InvalidArgument {
                previous: Some(previous),
                ..
            } => Self::new(class, message, 0).append_previous(previous.into()),
            Error::InvalidArgument { previous: None, .. } | Error::Logic(_) => {
                Self::new(class, message, 0)
            }
        }
    }
}

impl From<symfony_type_info::Exception> for Error {
    fn from(exception: symfony_type_info::Exception) -> Self {
        Self::Php(exception.into())
    }
}

#[cfg(feature = "serializer")]
impl From<symfony_serializer::Error> for Error {
    fn from(error: symfony_serializer::Error) -> Self {
        Self::Php(error.to_thrown())
    }
}

#[cfg(feature = "validator")]
impl From<symfony_validator::exception::Error> for Error {
    fn from(error: symfony_validator::exception::Error) -> Self {
        Self::Php(error.to_thrown())
    }
}
