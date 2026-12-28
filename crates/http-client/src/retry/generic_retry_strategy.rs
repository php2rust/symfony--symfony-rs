//! Port of Symfony\Component\HttpClient\Retry\GenericRetryStrategy.php:
//! retries by status code (and method), with an exponential delay and
//! jitter.
//!
//! The status codes are PHP's array: a value is a status code retried for
//! every method, a key whose value is an array of methods is a status code
//! retried for those methods (0 stands for transport exceptions).
//! `random_int()` draws from the system's random source.
//!
//! Upstream: symfony/http-client Retry/GenericRetryStrategy.php

use php2rs_compatibility_tools::value::numeric::{float_to_string, int_cast};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::{Exception, Result};
use crate::response::AsyncContext;
use crate::retry::RetryStrategyInterface;

const CLASS: &str = "Symfony\\Component\\HttpClient\\Retry\\GenericRetryStrategy";

/// `GenericRetryStrategy::IDEMPOTENT_METHODS`.
pub const IDEMPOTENT_METHODS: [&str; 7] =
    ["GET", "HEAD", "PUT", "DELETE", "OPTIONS", "TRACE", "QUERY"];

fn idempotent_methods() -> Value {
    Value::Array(PhpArray::list(IDEMPOTENT_METHODS.map(Value::from)))
}

/// `GenericRetryStrategy::DEFAULT_RETRY_STATUS_CODES`.
pub fn default_retry_status_codes() -> PhpArray {
    let mut codes = PhpArray::new();
    codes.insert(0, idempotent_methods()); // for transport exceptions
    codes.insert(1, Value::Int(423));
    codes.insert(2, Value::Int(425));
    codes.insert(3, Value::Int(429));
    codes.insert(500, idempotent_methods());
    codes.insert(501, Value::Int(502));
    codes.insert(502, Value::Int(503));
    codes.insert(504, idempotent_methods());
    codes.insert(507, idempotent_methods());
    codes.insert(510, idempotent_methods());
    codes
}

/// `GenericRetryStrategy`.
#[derive(Debug, Clone)]
pub struct GenericRetryStrategy {
    status_codes: PhpArray,
    delay_ms: i64,
    multiplier: f64,
    max_delay_ms: i64,
    jitter: f64,
}

impl Default for GenericRetryStrategy {
    /// `new GenericRetryStrategy()`.
    fn default() -> Self {
        Self {
            status_codes: default_retry_status_codes(),
            delay_ms: 1000,
            multiplier: 2.0,
            max_delay_ms: 0,
            jitter: 0.1,
        }
    }
}

/// `in_array($needle, $haystack, true)`.
fn in_array(needle: &Value, haystack: &PhpArray) -> bool {
    haystack.values().any(|v| v.identical(needle))
}

/// `random_int($min, $max)`.
fn random_int(min: i64, max: i64) -> Result<i64> {
    let span = max.abs_diff(min).wrapping_add(1);
    let mut bytes = [0u8; 8];
    loop {
        getrandom::fill(&mut bytes)
            .map_err(|e| Exception::other("Random\\RandomException", e.to_string()))?;
        let drawn = u64::from_le_bytes(bytes);
        if 0 == span {
            return Ok(min.wrapping_add_unsigned(drawn));
        }
        // Rejection keeps every value equally likely.
        let zone = u64::MAX - (u64::MAX % span + 1) % span;
        if drawn <= zone {
            return Ok(min.wrapping_add_unsigned(drawn % span));
        }
    }
}

impl GenericRetryStrategy {
    /// `new GenericRetryStrategy($statusCodes, $delayMs, $multiplier,
    /// $maxDelayMs, $jitter)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a negative delay or max delay, a
    /// multiplier below one, or a jitter outside 0 to 1.
    pub fn new(
        status_codes: PhpArray,
        delay_ms: i64,
        multiplier: f64,
        max_delay_ms: i64,
        jitter: f64,
    ) -> Result<Self> {
        if delay_ms < 0 {
            return Err(Exception::invalid_argument(format!(
                "Delay must be greater than or equal to zero: \"{delay_ms}\" given."
            )));
        }

        if multiplier < 1.0 {
            return Err(Exception::invalid_argument(format!(
                "Multiplier must be greater than or equal to one: \"{}\" given.",
                float_to_string(multiplier)
            )));
        }

        if max_delay_ms < 0 {
            return Err(Exception::invalid_argument(format!(
                "Max delay must be greater than or equal to zero: \"{max_delay_ms}\" given."
            )));
        }

        if !(0.0..=1.0).contains(&jitter) {
            return Err(Exception::invalid_argument(format!(
                "Jitter must be between 0 and 1: \"{}\" given.",
                float_to_string(jitter)
            )));
        }

        Ok(Self {
            status_codes,
            delay_ms,
            multiplier,
            max_delay_ms,
            jitter,
        })
    }

    /// `new GenericRetryStrategy($statusCodes, $delayMs)` with the other
    /// arguments at their defaults.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a negative delay.
    pub fn with_codes(status_codes: PhpArray, delay_ms: i64) -> Result<Self> {
        Self::new(status_codes, delay_ms, 2.0, 0, 0.1)
    }

    /// Whether `status_codes[code]` is an array of methods that holds the
    /// request's method; `None` when it is no array.
    fn method_listed(&self, code: i64, context: &AsyncContext) -> Option<bool> {
        match self.status_codes.get(&Key::from(code)) {
            Some(Value::Array(methods)) => {
                Some(in_array(&context.get_info(Some("http_method")), methods))
            }
            _ => None,
        }
    }
}

impl RetryStrategyInterface for GenericRetryStrategy {
    fn should_retry(
        &self,
        context: &AsyncContext,
        _response_content: Option<&[u8]>,
        exception: Option<&Exception>,
    ) -> Result<Option<bool>> {
        let status_code = context.get_status_code();
        if in_array(&Value::Int(status_code), &self.status_codes) {
            return Ok(Some(true));
        }
        if let Some(listed) = self.method_listed(status_code, context) {
            return Ok(Some(listed));
        }
        if exception.is_none() {
            return Ok(Some(false));
        }

        if in_array(&Value::Int(0), &self.status_codes) {
            return Ok(Some(true));
        }
        if let Some(listed) = self.method_listed(0, context) {
            return Ok(Some(listed));
        }

        Ok(Some(false))
    }

    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "PHP's int and float arithmetic, and its (int) cast"
    )]
    fn get_delay(
        &self,
        context: &AsyncContext,
        _response_content: Option<&[u8]>,
        _exception: Option<&Exception>,
    ) -> Result<i64> {
        let retry_count = int_cast(&context.get_info(Some("retry_count")));
        let mut delay = self.delay_ms as f64 * self.multiplier.powf(retry_count as f64);

        if self.jitter > 0.0 {
            let randomness = (delay * self.jitter) as i64;
            delay += random_int(-randomness, randomness)? as f64;
        }

        if delay > self.max_delay_ms as f64 && 0 != self.max_delay_ms {
            return Ok(self.max_delay_ms);
        }

        Ok(delay as i64)
    }

    fn class(&self) -> &str {
        CLASS
    }
}
