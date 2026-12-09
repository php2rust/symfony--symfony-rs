//! Port of the exceptions of symfony/http-client that need no response:
//! `InvalidArgumentException` and `TransportException`.
//!
//! An [`Exception`] is one of the concrete classes, with its message. PHP
//! engine errors that the ported code can raise (a `TypeError` from a
//! built-in function) are [`Exception::Thrown`].
//!
//! Upstream: symfony/http-client Exception/InvalidArgumentException.php Exception/TransportException.php

use std::fmt;

use php_value::{PhpString, Thrown};
use symfony_http_client_contracts::exception::ExceptionInterface;

/// An exception of the component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exception {
    /// `InvalidArgumentException` (extends `\InvalidArgumentException`,
    /// implements `TransportExceptionInterface`).
    InvalidArgument(PhpString),
    /// `TransportException` (extends `\RuntimeException`, implements
    /// `TransportExceptionInterface`).
    Transport(PhpString),
    /// An engine error or a built-in function's exception.
    Thrown(Thrown),
}

/// The result of the component's operations.
pub type Result<T, E = Exception> = std::result::Result<T, E>;

const NAMESPACE: &str = "Symfony\\Component\\HttpClient\\Exception\\";

impl Exception {
    /// An `InvalidArgumentException`.
    pub fn invalid_argument(message: impl Into<PhpString>) -> Self {
        Self::InvalidArgument(message.into())
    }

    /// A `TransportException`.
    pub fn transport(message: impl Into<PhpString>) -> Self {
        Self::Transport(message.into())
    }

    /// The class, fully qualified.
    pub fn class(&self) -> String {
        match self {
            Self::InvalidArgument(_) => format!("{NAMESPACE}InvalidArgumentException"),
            Self::Transport(_) => format!("{NAMESPACE}TransportException"),
            Self::Thrown(thrown) => thrown.class.clone(),
        }
    }

    /// `getMessage()`.
    pub const fn message(&self) -> &PhpString {
        match self {
            Self::InvalidArgument(message) | Self::Transport(message) => message,
            Self::Thrown(thrown) => &thrown.message,
        }
    }

    /// The contract interface the class implements, if any.
    pub const fn interface(&self) -> Option<ExceptionInterface> {
        match self {
            Self::InvalidArgument(_) | Self::Transport(_) => Some(ExceptionInterface::Transport),
            Self::Thrown(_) => None,
        }
    }

    /// `instanceof $class`, for the class itself, its PHP parents and the
    /// contract interfaces.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.strip_prefix('\\').unwrap_or(class);
        if class == self.class() || class == "Throwable" {
            return true;
        }
        let parents: &[&str] = match self {
            Self::InvalidArgument(_) => {
                &["InvalidArgumentException", "LogicException", "Exception"]
            }
            Self::Transport(_) => &["RuntimeException", "Exception"],
            Self::Thrown(_) => &[],
        };
        parents.contains(&class) || self.interface().is_some_and(|i| i.is_a(class))
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message())
    }
}

impl std::error::Error for Exception {}

impl From<Thrown> for Exception {
    fn from(thrown: Thrown) -> Self {
        Self::Thrown(thrown)
    }
}
