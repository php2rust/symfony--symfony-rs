//! Port of Symfony\Component\Asset\Exception\ExceptionInterface.php,
//! InvalidArgumentException.php, LogicException.php, RuntimeException.php
//! and AssetNotFoundException.php: one error type, its class a [`Class`],
//! with the exceptions that pass through the component.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/RuntimeException.php Exception/AssetNotFoundException.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

/// The class of an [`Error`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// `Exception\InvalidArgumentException` (extends
    /// `\InvalidArgumentException`).
    InvalidArgument,
    /// `Exception\LogicException` (extends `\LogicException`).
    Logic,
    /// `Exception\RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// `Exception\AssetNotFoundException` (extends
    /// `Exception\RuntimeException`), with the alternatives.
    AssetNotFound,
    /// `\LogicException`.
    PhpLogic,
    /// `\JsonException`, from `json_decode()` (a previous exception).
    Json,
    /// `\Error` and its subclasses (`TypeError`, `ValueError`,
    /// `ArgumentCountError`): PHP refused a value; the message names it.
    PhpError,
    /// An exception of symfony/http-client or symfony/http-foundation
    /// that passes through; the message is its own.
    Passed,
}

impl Class {
    /// The PHP class name (`Passed` has none of its own).
    pub fn name(self) -> &'static str {
        match self {
            Self::InvalidArgument => {
                "Symfony\\Component\\Asset\\Exception\\InvalidArgumentException"
            }
            Self::Logic => "Symfony\\Component\\Asset\\Exception\\LogicException",
            Self::Runtime => "Symfony\\Component\\Asset\\Exception\\RuntimeException",
            Self::AssetNotFound => "Symfony\\Component\\Asset\\Exception\\AssetNotFoundException",
            Self::PhpLogic => "LogicException",
            Self::Json => "JsonException",
            Self::PhpError => "Error",
            Self::Passed => "(passed through)",
        }
    }

    /// `instanceof \RuntimeException`.
    pub fn is_runtime(self) -> bool {
        matches!(self, Self::Runtime | Self::AssetNotFound)
    }

    /// `instanceof \LogicException` (`\InvalidArgumentException` extends
    /// it).
    pub fn is_logic(self) -> bool {
        matches!(self, Self::InvalidArgument | Self::Logic | Self::PhpLogic)
    }

    /// `instanceof ExceptionInterface` (the component's own exceptions).
    pub fn is_asset(self) -> bool {
        matches!(
            self,
            Self::InvalidArgument | Self::Logic | Self::Runtime | Self::AssetNotFound
        )
    }
}

/// A thrown exception: its class, message, previous exception and, for an
/// `AssetNotFoundException`, the alternatives.
#[derive(Debug, Clone)]
pub struct Error {
    class: Class,
    message: Vec<u8>,
    alternatives: Vec<Vec<u8>>,
    previous: Option<Box<Self>>,
    /// What an object of an application threw ([`Class::Passed`]).
    thrown: Option<Box<Thrown>>,
}

/// The result of a call that may throw.
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Error {
    /// `new <class>($message)`.
    pub fn new(class: Class, message: impl Into<Vec<u8>>) -> Self {
        Self {
            class,
            message: message.into(),
            alternatives: Vec::new(),
            previous: None,
            thrown: None,
        }
    }

    /// `new AssetNotFoundException($message, $alternatives)`.
    pub fn asset_not_found(message: impl Into<Vec<u8>>, alternatives: Vec<Vec<u8>>) -> Self {
        Self {
            alternatives,
            ..Self::new(Class::AssetNotFound, message)
        }
    }

    /// The same exception with `previous` as its previous exception.
    #[must_use]
    pub fn with_previous(mut self, previous: Self) -> Self {
        self.previous = Some(Box::new(previous));
        self
    }

    /// The class.
    pub fn class(&self) -> Class {
        self.class
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &[u8] {
        &self.message
    }

    /// `getPrevious()`.
    pub fn get_previous(&self) -> Option<&Self> {
        self.previous.as_deref()
    }

    /// What an object of an application threw.
    pub fn thrown(&self) -> Option<&Thrown> {
        self.thrown.as_deref()
    }

    /// `AssetNotFoundException::getAlternatives()`.
    pub fn get_alternatives(&self) -> &[Vec<u8>] {
        &self.alternatives
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {}",
            self.class.name(),
            String::from_utf8_lossy(&self.message)
        )
    }
}

impl std::error::Error for Error {}

/// What an object of an application threw.
impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self {
            thrown: Some(Box::new(thrown.clone())),
            ..Self::new(Class::Passed, thrown.message.as_bytes())
        }
    }
}

impl From<symfony_http_client::Exception> for Error {
    fn from(exception: symfony_http_client::Exception) -> Self {
        Self::new(Class::Passed, exception.message().as_bytes().to_vec())
    }
}

impl From<symfony_http_foundation::exception::Error> for Error {
    fn from(error: symfony_http_foundation::exception::Error) -> Self {
        Self::new(Class::Passed, error.message().as_bytes().to_vec())
    }
}
