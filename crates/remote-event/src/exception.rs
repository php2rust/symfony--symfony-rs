//! The exceptions of symfony/remote-event.
//!
//! Upstream: symfony/remote-event Exception/ExceptionInterface.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/ParseException.php Exception/RuntimeException.php

use std::fmt;
use std::sync::Arc;

/// `Symfony\Component\RemoteEvent\Exception\ExceptionInterface`.
pub const EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\RemoteEvent\\Exception\\ExceptionInterface";

/// The class of an [`Exception`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExceptionClass {
    /// `Exception\InvalidArgumentException`.
    InvalidArgument,
    /// `Exception\LogicException`.
    Logic,
    /// `Exception\ParseException` (an `Exception\InvalidArgumentException`).
    Parse,
    /// `Exception\RuntimeException`.
    Runtime,
}

impl ExceptionClass {
    /// The full class name, as `$e::class` gives it.
    pub fn name(self) -> &'static str {
        match self {
            Self::InvalidArgument => {
                "Symfony\\Component\\RemoteEvent\\Exception\\InvalidArgumentException"
            }
            Self::Logic => "Symfony\\Component\\RemoteEvent\\Exception\\LogicException",
            Self::Parse => "Symfony\\Component\\RemoteEvent\\Exception\\ParseException",
            Self::Runtime => "Symfony\\Component\\RemoteEvent\\Exception\\RuntimeException",
        }
    }

    /// The parent classes and interfaces, nearest first.
    pub fn parents(self) -> &'static [&'static str] {
        match self {
            Self::InvalidArgument => &[
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Logic => &[
                EXCEPTION_INTERFACE,
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Parse => &[
                "Symfony\\Component\\RemoteEvent\\Exception\\InvalidArgumentException",
                EXCEPTION_INTERFACE,
                "InvalidArgumentException",
                "LogicException",
                "Exception",
                "Throwable",
            ],
            Self::Runtime => &[
                EXCEPTION_INTERFACE,
                "RuntimeException",
                "Exception",
                "Throwable",
            ],
        }
    }
}

/// A thrown exception, with what it wraps (`getPrevious()`).
#[derive(Clone)]
pub struct Exception {
    class: ExceptionClass,
    message: String,
    previous: Option<Arc<dyn std::error::Error + Send + Sync>>,
}

impl Exception {
    /// `new $class($message)`.
    pub fn new(class: ExceptionClass, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            previous: None,
        }
    }

    /// `new $class($message, 0, $previous)`.
    pub fn with_previous(
        class: ExceptionClass,
        message: impl Into<String>,
        previous: Arc<dyn std::error::Error + Send + Sync>,
    ) -> Self {
        Self {
            class,
            message: message.into(),
            previous: Some(previous),
        }
    }

    /// `$e::class`.
    pub fn class(&self) -> ExceptionClass {
        self.class
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `getPrevious()`.
    pub fn previous(&self) -> Option<&Arc<dyn std::error::Error + Send + Sync>> {
        self.previous.as_ref()
    }

    /// `$e instanceof $class` (a leading `\` is ignored, case is not).
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.name().eq_ignore_ascii_case(class)
            || self
                .class
                .parents()
                .iter()
                .any(|parent| parent.eq_ignore_ascii_case(class))
    }
}

impl fmt::Debug for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exception")
            .field("class", &self.class.name())
            .field("message", &self.message)
            .field("previous", &self.previous.as_ref().map(ToString::to_string))
            .finish()
    }
}

impl fmt::Display for Exception {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Exception {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

/// `Result` with a thrown [`Exception`].
pub type Result<T> = std::result::Result<T, Exception>;
