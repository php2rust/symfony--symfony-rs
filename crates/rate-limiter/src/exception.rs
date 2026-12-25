//! Port of Symfony\Component\RateLimiter\Exception\*.php, with the PHP
//! exceptions the component throws itself (`\InvalidArgumentException`,
//! `\LogicException`) and the ones it lets through (an options resolver
//! exception, a date exception, a cache pool error, a lock exception).
//!
//! PHP's exceptions form a class hierarchy that callers test with
//! `instanceof`; here one [`Error`] enum carries them, and
//! [`Error::class`] and [`Error::is_a`] answer those tests.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Exception/InvalidIntervalException.php Exception/MaxWaitDurationExceededException.php Exception/RateLimitExceededException.php Exception/ReserveNotSupportedException.php

use std::fmt;

use php_date::{DateError, DateTimeImmutable};
use psr_cache::Throwable;
use symfony_options_resolver::Error as OptionsError;

use crate::rate_limit::RateLimit;

/// An exception the component throws or lets through.
#[derive(Debug, Clone)]
pub enum Error {
    /// `\InvalidArgumentException`.
    InvalidArgument(String),
    /// `\LogicException`.
    Logic(String),
    /// `InvalidIntervalException` (extends `\LogicException`).
    InvalidInterval(String),
    /// `MaxWaitDurationExceededException` (extends `\RuntimeException`):
    /// the message and the rate limit at the time of the refusal.
    MaxWaitDurationExceeded {
        message: String,
        rate_limit: Box<RateLimit>,
    },
    /// `RateLimitExceededException` (extends `\RuntimeException`), with
    /// the message "Rate Limit Exceeded".
    RateLimitExceeded(Box<RateLimit>),
    /// `ReserveNotSupportedException` (extends `\BadMethodCallException`)
    /// for the limiter class named.
    ReserveNotSupported(String),
    /// An exception of symfony/options-resolver, from
    /// `RateLimiterFactory`'s options.
    Options(OptionsError),
    /// An exception of PHP's date extension (or a date this port does not
    /// read).
    Date(DateError),
    /// `\DateMalformedIntervalStringException` of `new \DateInterval()`.
    DateMalformedInterval(String),
    /// An error of the PSR-6 pool behind `CacheStorage`.
    Cache(Throwable),
    /// An exception of symfony/lock, from the limiter's lock.
    Lock(symfony_lock::Exception),
    /// `\TypeError`: an option of the wrong type reached a limiter's
    /// constructor.
    Type(String),
}

impl Error {
    /// The PHP class name, as `$e::class` gives it.
    pub fn class(&self) -> &str {
        match self {
            Self::InvalidArgument(_) => "InvalidArgumentException",
            Self::Logic(_) => "LogicException",
            Self::InvalidInterval(_) => {
                "Symfony\\Component\\RateLimiter\\Exception\\InvalidIntervalException"
            }
            Self::MaxWaitDurationExceeded { .. } => {
                "Symfony\\Component\\RateLimiter\\Exception\\MaxWaitDurationExceededException"
            }
            Self::RateLimitExceeded(_) => {
                "Symfony\\Component\\RateLimiter\\Exception\\RateLimitExceededException"
            }
            Self::ReserveNotSupported(_) => {
                "Symfony\\Component\\RateLimiter\\Exception\\ReserveNotSupportedException"
            }
            Self::Options(e) => e.class().name(),
            Self::Date(e) => e.class(),
            Self::DateMalformedInterval(_) => "DateMalformedIntervalStringException",
            Self::Cache(_) => psr_cache::CACHE_EXCEPTION,
            Self::Lock(e) => e.class_name(),
            Self::Type(_) => "TypeError",
        }
    }

    /// `$e->getMessage()`.
    pub fn message(&self) -> String {
        match self {
            Self::InvalidArgument(m)
            | Self::Logic(m)
            | Self::InvalidInterval(m)
            | Self::DateMalformedInterval(m)
            | Self::Type(m) => m.clone(),
            Self::MaxWaitDurationExceeded { message, .. } => message.clone(),
            Self::RateLimitExceeded(_) => "Rate Limit Exceeded".to_owned(),
            Self::ReserveNotSupported(class) => {
                format!("Reserving tokens is not supported by \"{class}\".")
            }
            Self::Options(e) => String::from_utf8_lossy(e.message().as_bytes()).into_owned(),
            Self::Date(e) => e.message().to_owned(),
            Self::Cache(e) => e.to_string(),
            Self::Lock(e) => e.message().to_owned(),
        }
    }

    /// `$e instanceof $class` for the exception classes this component
    /// names and their PHP parents.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if self.class() == class {
            return true;
        }
        match self {
            Self::InvalidArgument(_) | Self::InvalidInterval(_) => class == "LogicException",
            Self::MaxWaitDurationExceeded { .. } | Self::RateLimitExceeded(_) => {
                class == "RuntimeException"
            }
            Self::ReserveNotSupported(_) => {
                matches!(class, "BadMethodCallException" | "LogicException")
            }
            Self::Options(e) => match class {
                "LogicException" => e.class().is_logic(),
                "InvalidArgumentException" => e.class().is_invalid_argument(),
                "RuntimeException" => e.class().is_runtime(),
                _ => false,
            },
            Self::Lock(e) => e.is_a(class),
            Self::Logic(_)
            | Self::Date(_)
            | Self::DateMalformedInterval(_)
            | Self::Cache(_)
            | Self::Type(_) => false,
        }
    }

    /// `getRateLimit()` of a `MaxWaitDurationExceededException` or a
    /// `RateLimitExceededException`.
    pub fn get_rate_limit(&self) -> Option<&RateLimit> {
        match self {
            Self::MaxWaitDurationExceeded { rate_limit, .. }
            | Self::RateLimitExceeded(rate_limit) => Some(rate_limit),
            _ => None,
        }
    }

    /// `getRetryAfter()` of a `RateLimitExceededException`.
    pub fn get_retry_after(&self) -> Option<&DateTimeImmutable> {
        match self {
            Self::RateLimitExceeded(rate_limit) => Some(rate_limit.get_retry_after()),
            _ => None,
        }
    }

    /// `getRemainingTokens()` of a `RateLimitExceededException`.
    pub fn get_remaining_tokens(&self) -> Option<i64> {
        match self {
            Self::RateLimitExceeded(rate_limit) => Some(rate_limit.get_remaining_tokens()),
            _ => None,
        }
    }

    /// `getLimit()` of a `RateLimitExceededException`.
    pub fn get_limit(&self) -> Option<i64> {
        match self {
            Self::RateLimitExceeded(rate_limit) => Some(rate_limit.get_limit()),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class(), self.message())
    }
}

impl std::error::Error for Error {}

impl From<OptionsError> for Error {
    fn from(error: OptionsError) -> Self {
        Self::Options(error)
    }
}

impl From<symfony_lock::Exception> for Error {
    fn from(error: symfony_lock::Exception) -> Self {
        Self::Lock(error)
    }
}

impl From<DateError> for Error {
    fn from(error: DateError) -> Self {
        Self::Date(error)
    }
}
