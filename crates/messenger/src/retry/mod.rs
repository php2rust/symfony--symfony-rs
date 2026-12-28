//! Port of Symfony\Component\Messenger\Retry\RetryStrategyInterface.php and
//! MultiplierRetryStrategy.php: whether and when a failed message is
//! retried.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Retry/RetryStrategyInterface.php Retry/MultiplierRetryStrategy.php

mod retry_decider;

pub use retry_decider::RetryDecider;

use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result, Throwable, thrown};
use crate::stamp::RedeliveryStamp;

/// `RetryStrategyInterface`.
pub trait RetryStrategyInterface: Send + Sync {
    /// `isRetryable($message, $throwable)`.
    fn is_retryable(&self, message: &Envelope, throwable: Option<&Throwable>) -> bool;

    /// `getWaitingTime($message, $throwable)`: milliseconds.
    ///
    /// # Errors
    ///
    /// PHP's `\Random\RandomException` when the system has no source of
    /// randomness.
    fn get_waiting_time(&self, message: &Envelope, throwable: Option<&Throwable>) -> Result<i64>;
}

/// `MultiplierRetryStrategy`.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiplierRetryStrategy {
    max_retries: i64,
    delay_milliseconds: i64,
    multiplier: f64,
    max_delay_milliseconds: i64,
    jitter: f64,
}

impl Default for MultiplierRetryStrategy {
    fn default() -> Self {
        Self {
            max_retries: 3,
            delay_milliseconds: 1000,
            multiplier: 1.0,
            max_delay_milliseconds: 0,
            jitter: 0.1,
        }
    }
}

/// PHP's `%s` of a float (`1.5`, `0.5`, `-1`).
pub(crate) fn php_float(value: f64) -> String {
    php2rs_compatibility_tools::value::numeric::float_to_string(value)
}

impl MultiplierRetryStrategy {
    /// `new MultiplierRetryStrategy($maxRetries, $delayMilliseconds,
    /// $multiplier, $maxDelayMilliseconds, $jitter)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a negative delay, a multiplier
    /// below 1, or a jitter outside 0..1.
    pub fn new(
        max_retries: i64,
        delay_milliseconds: i64,
        multiplier: f64,
        max_delay_milliseconds: i64,
        jitter: f64,
    ) -> Result<Self> {
        let invalid = |message: String| {
            Err(MessengerException::new(ExceptionClass::InvalidArgument, message).into())
        };
        if delay_milliseconds < 0 {
            return invalid(format!(
                "Delay must be greater than or equal to zero: \"{delay_milliseconds}\" given."
            ));
        }
        if multiplier < 1.0 {
            return invalid(format!(
                "Multiplier must be greater than zero: \"{}\" given.",
                php_float(multiplier)
            ));
        }
        if max_delay_milliseconds < 0 {
            return invalid(format!(
                "Max delay must be greater than or equal to zero: \"{max_delay_milliseconds}\" given."
            ));
        }
        if !(0.0..=1.0).contains(&jitter) {
            return invalid(format!(
                "Jitter must be between 0 and 1: \"{}\" given.",
                php_float(jitter)
            ));
        }
        Ok(Self {
            max_retries,
            delay_milliseconds,
            multiplier,
            max_delay_milliseconds,
            jitter,
        })
    }
}

/// `(int) min(PHP_INT_MAX, $float)` for a float that is not NaN.
#[expect(
    clippy::cast_possible_truncation,
    reason = "PHP's (int) of a float below PHP_INT_MAX"
)]
pub(crate) fn int_min_max(value: f64) -> i64 {
    // PHP compares PHP_INT_MAX as the float 2^63.
    if value >= 9_223_372_036_854_775_808.0 {
        i64::MAX
    } else {
        value as i64
    }
}

/// `random_int($min, $max)`, uniform, from the OS.
pub(crate) fn random_int(min: i64, max: i64) -> Result<i64> {
    let span = max.abs_diff(min);
    if span == u64::MAX {
        return Ok(i64::from_le_bytes(random_bytes()?));
    }
    let range = span + 1;
    // Rejection sampling: drop the values of the last, partial block.
    let limit = u64::MAX - u64::MAX % range;
    loop {
        let n = u64::from_le_bytes(random_bytes()?);
        if n < limit {
            return Ok(min.wrapping_add_unsigned(n % range));
        }
    }
}

fn random_bytes() -> Result<[u8; 8]> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes)
        .map_err(|_| thrown("Random\\RandomException", "Failed to read random bytes"))?;
    Ok(bytes)
}

impl RetryStrategyInterface for MultiplierRetryStrategy {
    fn is_retryable(&self, message: &Envelope, _throwable: Option<&Throwable>) -> bool {
        RedeliveryStamp::get_retry_count_from_envelope(message) < self.max_retries
    }

    fn get_waiting_time(&self, message: &Envelope, _throwable: Option<&Throwable>) -> Result<i64> {
        let retries = RedeliveryStamp::get_retry_count_from_envelope(message);
        #[expect(clippy::cast_precision_loss, reason = "PHP's int * float")]
        let mut delay = self.delay_milliseconds as f64 * self.multiplier.powf(retries as f64);

        if self.jitter > 0.0 {
            let randomness = int_min_max(delay * self.jitter);
            #[expect(clippy::cast_precision_loss, reason = "PHP's float + int")]
            let jitter = random_int(-randomness, randomness)? as f64;
            delay += jitter;
        }

        #[expect(clippy::cast_precision_loss, reason = "PHP's float > int")]
        if delay > self.max_delay_milliseconds as f64 && self.max_delay_milliseconds != 0 {
            return Ok(self.max_delay_milliseconds);
        }

        Ok(int_min_max(delay.ceil()))
    }
}
