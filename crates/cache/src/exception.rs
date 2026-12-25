//! The component's exceptions: `InvalidArgumentException`, `LogicException`,
//! `CacheException` and `BadMethodCallException`. Each implements
//! psr/cache's and psr/simple-cache's interface of the same role.
//!
//! Upstream: symfony/cache Exception/InvalidArgumentException.php Exception/LogicException.php Exception/CacheException.php Exception/BadMethodCallException.php

use std::error::Error;
use std::fmt;

use psr_cache::Throwable;

/// Which of the component's exception classes was thrown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `InvalidArgumentException` (`\InvalidArgumentException`): an invalid
    /// key, tag or argument.
    InvalidArgument,
    /// `LogicException` (`\LogicException`).
    Logic,
    /// `CacheException` (`\Exception`).
    Cache,
    /// `BadMethodCallException` (`\BadMethodCallException`).
    BadMethodCall,
}

/// An exception of the component: its class and message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exception {
    pub kind: Kind,
    pub message: String,
}

impl Exception {
    pub fn new(kind: Kind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// A thrown `InvalidArgumentException`.
    pub fn invalid_argument(message: impl Into<String>) -> Throwable {
        Self::new(Kind::InvalidArgument, message).thrown()
    }

    /// A thrown `LogicException`.
    pub fn logic(message: impl Into<String>) -> Throwable {
        Self::new(Kind::Logic, message).thrown()
    }

    /// A thrown `CacheException`.
    pub fn cache(message: impl Into<String>) -> Throwable {
        Self::new(Kind::Cache, message).thrown()
    }

    /// The exception as a thrown `\Throwable`.
    pub fn thrown(self) -> Throwable {
        Throwable::from(Box::new(self) as Box<dyn Error + Send + Sync>)
    }

    /// The class name, as `get_class()` gives it.
    pub const fn class(&self) -> &'static str {
        match self.kind {
            Kind::InvalidArgument => {
                "Symfony\\Component\\Cache\\Exception\\InvalidArgumentException"
            }
            Kind::Logic => "Symfony\\Component\\Cache\\Exception\\LogicException",
            Kind::Cache => "Symfony\\Component\\Cache\\Exception\\CacheException",
            Kind::BadMethodCall => "Symfony\\Component\\Cache\\Exception\\BadMethodCallException",
        }
    }

    /// `$e instanceof $class` for the class, its parents and interfaces.
    pub fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let parents: &[&str] = match self.kind {
            Kind::InvalidArgument => &[
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Psr\\Cache\\InvalidArgumentException",
                "Psr\\SimpleCache\\InvalidArgumentException",
            ],
            Kind::Logic => &["LogicException", "Exception"],
            Kind::Cache => &["Exception"],
            Kind::BadMethodCall => &[
                "BadMethodCallException",
                "BadFunctionCallException",
                "LogicException",
                "Exception",
            ],
        };
        let shared = [
            "Throwable",
            "Psr\\Cache\\CacheException",
            "Psr\\SimpleCache\\CacheException",
        ];
        class.eq_ignore_ascii_case(self.class())
            || parents
                .iter()
                .chain(shared.iter())
                .any(|p| class.eq_ignore_ascii_case(p))
    }

    /// The component's exception behind a thrown error, if it is one.
    pub fn of<'a>(error: &'a (dyn Error + Send + Sync + 'static)) -> Option<&'a Self> {
        error.downcast_ref::<Self>()
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for Exception {}
