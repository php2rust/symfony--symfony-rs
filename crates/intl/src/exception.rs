//! symfony/intl's exceptions (`Exception/*`), and the PHP exceptions its
//! classes let through.
//!
//! Upstream: symfony/intl Exception/ExceptionInterface.php Exception/MissingResourceException.php
//! Upstream: symfony/intl Exception/OutOfBoundsException.php Exception/ResourceBundleNotFoundException.php
//! Upstream: symfony/intl Exception/RuntimeException.php

use std::error;
use std::fmt::{self, Display, Formatter};

/// An exception symfony/intl throws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `MissingResourceException`, with the exception it wraps.
    MissingResource {
        message: String,
        previous: Option<Box<Self>>,
    },
    /// `ResourceBundleNotFoundException`.
    ResourceBundleNotFound(String),
    /// `OutOfBoundsException`.
    OutOfBounds(String),
    /// `RuntimeException`.
    Runtime(String),
    /// PHP's `\InvalidArgumentException` (`Currencies::isValidIn*()`).
    PhpInvalidArgument(String),
    /// What PHP's date classes throw (`\DateInvalidTimeZoneException`).
    Date {
        class: &'static str,
        message: String,
    },
    /// `IntlException` from `new \Collator()`.
    Intl(String),
    /// What this port does not do (not a PHP exception).
    Unsupported(String),
}

impl Error {
    /// The PHP class of the exception.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        match self {
            Self::MissingResource { .. } => {
                r"Symfony\Component\Intl\Exception\MissingResourceException"
            }
            Self::ResourceBundleNotFound(_) => {
                r"Symfony\Component\Intl\Exception\ResourceBundleNotFoundException"
            }
            Self::OutOfBounds(_) => r"Symfony\Component\Intl\Exception\OutOfBoundsException",
            Self::Runtime(_) => r"Symfony\Component\Intl\Exception\RuntimeException",
            Self::PhpInvalidArgument(_) => "InvalidArgumentException",
            Self::Date { class, .. } => class,
            Self::Intl(_) => "IntlException",
            Self::Unsupported(_) => "",
        }
    }

    /// The exception's message.
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::MissingResource { message, .. }
            | Self::Date { message, .. }
            | Self::ResourceBundleNotFound(message)
            | Self::OutOfBounds(message)
            | Self::Runtime(message)
            | Self::PhpInvalidArgument(message)
            | Self::Intl(message)
            | Self::Unsupported(message) => message,
        }
    }

    /// `getPrevious()`.
    #[must_use]
    pub fn previous(&self) -> Option<&Self> {
        match self {
            Self::MissingResource { previous, .. } => previous.as_deref(),
            _ => None,
        }
    }

    /// Whether this is a `MissingResourceException`.
    #[must_use]
    pub const fn is_missing_resource(&self) -> bool {
        matches!(self, Self::MissingResource { .. })
    }

    pub(crate) fn missing(message: impl Into<String>) -> Self {
        Self::MissingResource {
            message: message.into(),
            previous: None,
        }
    }
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        self.previous().map(|e| e as _)
    }
}

impl From<php2rs_compatibility_tools::date::DateError> for Error {
    fn from(e: php2rs_compatibility_tools::date::DateError) -> Self {
        match e {
            php2rs_compatibility_tools::date::DateError::Unsupported(m) => Self::Unsupported(m),
            e => Self::Date {
                class: e.class(),
                message: e.message().to_owned(),
            },
        }
    }
}
