//! Port of Symfony\Component\HttpKernel\Attribute\WithHttpStatus.php and
//! WithLogLevel.php: the attributes an exception class (or one of its
//! interfaces) carries to set the status code, headers and log level
//! `ErrorListener` uses for it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Attribute/WithHttpStatus.php Attribute/WithLogLevel.php

pub mod as_targeted_value_resolver;

use php_value::PhpArray;
use psr_log::LogLevel;

use crate::exception::{PhpClass, PhpException};

/// `#[WithHttpStatus($statusCode, $headers)]`, or an attribute class that
/// extends it.
#[derive(Debug, Clone, PartialEq)]
pub struct WithHttpStatus {
    /// The attribute's class: `WithHttpStatus::CLASS` or a subclass.
    pub class: &'static str,
    pub status_code: i64,
    pub headers: PhpArray,
}

impl WithHttpStatus {
    /// `Symfony\Component\HttpKernel\Attribute\WithHttpStatus`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\WithHttpStatus";

    /// `new WithHttpStatus($statusCode, $headers)`.
    pub fn new(status_code: i64, headers: PhpArray) -> Self {
        Self {
            class: Self::CLASS,
            status_code,
            headers,
        }
    }

    /// The same attribute as an instance of a subclass.
    #[must_use]
    pub fn of_class(mut self, class: &'static str) -> Self {
        self.class = class;
        self
    }
}

/// `#[WithLogLevel($level)]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithLogLevel {
    /// `$level`, as given.
    pub level: String,
}

impl WithLogLevel {
    /// `Symfony\Component\HttpKernel\Attribute\WithLogLevel`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\WithLogLevel";

    /// `new WithLogLevel($level)`: a `Psr\Log\LogLevel` constant's value,
    /// in any case.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for any other level.
    pub fn new(level: impl Into<String>) -> Result<Self, PhpException> {
        let level = level.into();
        if log_level(&level).is_none() {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                format!("Invalid log level \"{level}\"."),
            ));
        }
        Ok(Self { level })
    }

    /// The level, as a PSR-3 level.
    pub fn log_level(&self) -> LogLevel {
        log_level(&self.level).unwrap_or(LogLevel::Debug)
    }
}

/// The `LogLevel` constant named `strtoupper($level)`.
pub fn log_level(level: &str) -> Option<LogLevel> {
    LogLevel::ALL
        .into_iter()
        .find(|l| l.as_str().eq_ignore_ascii_case(level))
}
