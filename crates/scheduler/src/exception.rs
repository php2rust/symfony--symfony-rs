//! Port of Symfony\Component\Scheduler\Exception: `ExceptionInterface`
//! and its `InvalidArgumentException`, `LogicException` and
//! `RuntimeException`, as one error type with the class it stands for.
//! An exception of another component that passes through the scheduler
//! (a lock, a cache, a message handler) keeps its class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/RuntimeException.php

use std::fmt;

use php2rs_compatibility_tools::value::Thrown;

/// The class of an [`Error`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    /// `Symfony\Component\Scheduler\Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Symfony\Component\Scheduler\Exception\LogicException`.
    Logic,
    /// `Symfony\Component\Scheduler\Exception\RuntimeException`.
    Runtime,
    /// An exception of another class (PHP's `\LogicException`, a lock or
    /// cache exception, what a handler throws).
    Other(String),
}

impl Class {
    /// The PHP class name.
    pub fn name(&self) -> &str {
        match self {
            Self::InvalidArgument => {
                "Symfony\\Component\\Scheduler\\Exception\\InvalidArgumentException"
            }
            Self::Logic => "Symfony\\Component\\Scheduler\\Exception\\LogicException",
            Self::Runtime => "Symfony\\Component\\Scheduler\\Exception\\RuntimeException",
            Self::Other(name) => name,
        }
    }
}

/// `Symfony\Component\Scheduler\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Scheduler\\Exception\\ExceptionInterface";

/// A scheduler exception, or one that passed through the scheduler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    class: Class,
    message: String,
}

impl Error {
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
        }
    }

    /// An `InvalidArgumentException`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidArgument, message)
    }

    /// A `LogicException`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(Class::Logic, message)
    }

    /// A `RuntimeException`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(Class::Runtime, message)
    }

    /// An exception of another class.
    pub fn other(class: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(Class::Other(class.into()), message)
    }

    /// What PHP code threw.
    pub fn thrown(thrown: &Thrown) -> Self {
        Self::other(
            thrown.class.clone(),
            thrown.message.to_string_lossy().into_owned(),
        )
    }

    /// A lock exception, with its class.
    pub fn lock(error: &symfony_lock::Exception) -> Self {
        Self::other(error.class_name(), error.message())
    }

    /// A cache exception (`Psr\Cache\CacheException` and the like).
    pub fn cache(error: &psr_cache::Throwable) -> Self {
        Self::other("Exception", error.to_string())
    }

    pub const fn class(&self) -> &Class {
        &self.class
    }

    /// `$e::class`.
    pub fn class_name(&self) -> &str {
        self.class.name()
    }

    /// `$e->getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `$e instanceof $class` for the scheduler's classes, their PHP
    /// parents (`\InvalidArgumentException`, `\LogicException`,
    /// `\RuntimeException`) and `ExceptionInterface`.
    pub fn instance_of(&self, class: &str) -> bool {
        let parent = match self.class {
            Class::InvalidArgument => "InvalidArgumentException",
            Class::Logic => "LogicException",
            Class::Runtime => "RuntimeException",
            Class::Other(ref name) => return name == class,
        };
        class == self.class.name()
            || class == parent
            || class == EXCEPTION_INTERFACE
            || class == "Throwable"
            || class == "Exception"
            || (parent == "InvalidArgumentException" && class == "LogicException")
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
