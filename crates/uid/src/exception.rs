//! Port of Symfony\Component\Uid\Exception\InvalidArgumentException.php
//! and LogicException.php: the errors of this crate, with the raw value
//! that failed validation (`$invalidValue`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Exception/InvalidArgumentException.php Exception/LogicException.php

use std::fmt;

/// The class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `Symfony\Component\Uid\Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Symfony\Component\Uid\Exception\LogicException`.
    Logic,
    /// Input this port does not reproduce; not a PHP class. It is refused
    /// rather than approximated.
    NotPorted,
}

impl Class {
    /// The class name, as `$e::class` gives it.
    pub const fn name(self) -> &'static str {
        self.ancestry()[0]
    }

    /// The classes and interfaces it is an instance of, itself first.
    pub const fn ancestry(self) -> &'static [&'static str] {
        match self {
            Self::InvalidArgument => &[
                "Symfony\\Component\\Uid\\Exception\\InvalidArgumentException",
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Logic => &[
                "Symfony\\Component\\Uid\\Exception\\LogicException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::NotPorted => &["NotPorted"],
        }
    }
}

/// An exception of this component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: Class,
    message: String,
    invalid_value: Option<Vec<u8>>,
}

impl Error {
    /// `new InvalidArgumentException($message, $invalidValue)`.
    pub fn invalid_argument(message: impl Into<String>, invalid_value: Option<&[u8]>) -> Self {
        Self {
            class: Class::InvalidArgument,
            message: message.into(),
            invalid_value: invalid_value.map(<[u8]>::to_vec),
        }
    }

    /// `new LogicException($message)`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self {
            class: Class::Logic,
            message: message.into(),
            invalid_value: None,
        }
    }

    /// Input this port does not reproduce.
    pub fn not_ported(message: impl Into<String>) -> Self {
        Self {
            class: Class::NotPorted,
            message: message.into(),
            invalid_value: None,
        }
    }

    /// The class.
    pub const fn class(&self) -> Class {
        self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `$invalidValue` of an `InvalidArgumentException` (a string here,
    /// `null` as `None`).
    pub fn invalid_value(&self) -> Option<&[u8]> {
        self.invalid_value.as_deref()
    }

    /// `$e instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class
            .ancestry()
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl std::error::Error for Error {}

/// A result of this component.
pub type Result<T> = std::result::Result<T, Error>;
