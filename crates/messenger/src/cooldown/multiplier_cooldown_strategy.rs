//! Port of Symfony\Component\Messenger\Cooldown\MultiplierCooldownStrategy.php:
//! cools a transport down once a number of failures in a row is reached.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Cooldown/MultiplierCooldownStrategy.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;
use psr_log::{LoggerInterface, context};
use symfony_clock::{Clock, DatePoint, SharedClock};

use super::{CooldownStatus, CooldownStrategyInterface};
use crate::Envelope;
use crate::exception::{ExceptionClass, MessengerException, Result, Throwable, thrown};
use crate::retry::{RetryDecider, int_min_max, php_float, random_int};

const REJECT_REDELIVERED_MESSAGE_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\RejectRedeliveredMessageException";

#[derive(Debug, Default)]
struct State {
    failure_counts: HashMap<String, i64>,
    cooldown_ends: HashMap<String, f64>,
}

/// `MultiplierCooldownStrategy` (final). The count and the cooldowns are
/// kept in memory, so each worker counts its own failures.
pub struct MultiplierCooldownStrategy {
    failure_threshold: i64,
    delay_milliseconds: i64,
    multiplier: f64,
    max_delay_milliseconds: i64,
    jitter: f64,
    logger: Option<Arc<dyn LoggerInterface>>,
    clock: SharedClock,
    state: Mutex<State>,
}

impl fmt::Debug for MultiplierCooldownStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MultiplierCooldownStrategy")
            .finish_non_exhaustive()
    }
}

impl Default for MultiplierCooldownStrategy {
    /// `new MultiplierCooldownStrategy()`.
    fn default() -> Self {
        Self {
            failure_threshold: 5,
            delay_milliseconds: 1000,
            multiplier: 2.0,
            max_delay_milliseconds: 60_000,
            jitter: 0.1,
            logger: None,
            clock: Arc::new(Clock::new(None, None)),
            state: Mutex::default(),
        }
    }
}

impl MultiplierCooldownStrategy {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Cooldown\\MultiplierCooldownStrategy";

    /// `new MultiplierCooldownStrategy($failureThreshold,
    /// $delayMilliseconds, $multiplier, $maxDelayMilliseconds, $jitter)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a threshold below 1, a negative
    /// delay, a multiplier below 1, or a jitter outside 0..1.
    pub fn new(
        failure_threshold: i64,
        delay_milliseconds: i64,
        multiplier: f64,
        max_delay_milliseconds: i64,
        jitter: f64,
    ) -> Result<Self> {
        let invalid = |message: String| {
            Err(MessengerException::new(ExceptionClass::InvalidArgument, message).into())
        };
        if failure_threshold < 1 {
            return invalid(format!(
                "Failure threshold must be greater than zero: \"{failure_threshold}\" given."
            ));
        }
        if delay_milliseconds < 0 {
            return invalid(format!(
                "Delay must be greater than or equal to zero: \"{delay_milliseconds}\" given."
            ));
        }
        if multiplier < 1.0 {
            return invalid(format!(
                "Multiplier must be greater than or equal to one: \"{}\" given.",
                php_float(multiplier)
            ));
        }
        if max_delay_milliseconds < 0 {
            return invalid(format!(
                "Max delay must be greater than or equal to zero: \"{max_delay_milliseconds}\" given."
            ));
        }
        if jitter < 0.0 || jitter > 1.0 {
            return invalid(format!(
                "Jitter must be between 0 and 1: \"{}\" given.",
                php_float(jitter)
            ));
        }
        Ok(Self {
            failure_threshold,
            delay_milliseconds,
            multiplier,
            max_delay_milliseconds,
            jitter,
            ..Self::default()
        })
    }

    /// The same with `$logger`.
    #[must_use]
    pub fn with_logger(mut self, logger: Option<Arc<dyn LoggerInterface>>) -> Self {
        self.logger = logger;
        self
    }

    /// The same with `$clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: SharedClock) -> Self {
        self.clock = clock;
        self
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get_delay(&self, further_failures: i64, throwable: &Throwable) -> Result<i64> {
        #[expect(clippy::cast_precision_loss, reason = "PHP's int * float")]
        let mut delay =
            self.delay_milliseconds as f64 * self.multiplier.powf(further_failures as f64);

        if self.jitter > 0.0 {
            let randomness = int_min_max(delay * self.jitter);
            #[expect(clippy::cast_precision_loss, reason = "PHP's float + int")]
            let jitter = random_int(-randomness, randomness)? as f64;
            delay += jitter;
        }

        // the retry delay asked by the failure, like the "Retry-After" header of an API, is a minimum
        #[expect(clippy::cast_precision_loss, reason = "PHP's float > int")]
        let (minimum, maximum) = (
            RetryDecider::get_delay_from_exception(throwable).unwrap_or(0) as f64,
            self.max_delay_milliseconds as f64,
        );
        delay = delay.max(minimum);

        if delay > maximum && self.max_delay_milliseconds != 0 {
            return Ok(self.max_delay_milliseconds);
        }

        Ok(int_min_max(delay.ceil()))
    }

    fn find_cooldown_end(&self, transport_name: &str) -> Option<f64> {
        let now = self.now();
        self.state()
            .cooldown_ends
            .get(transport_name)
            .copied()
            .filter(|end| *end > now)
    }

    fn now(&self) -> f64 {
        let now = self.clock.now();
        #[expect(clippy::cast_precision_loss, reason = "PHP's int + float")]
        let now = now.get_timestamp() as f64 + f64::from(now.get_microsecond()) / 1e6;
        now
    }
}

impl CooldownStrategyInterface for MultiplierCooldownStrategy {
    fn check_status(&self, transport_name: &str) -> Result<CooldownStatus> {
        let Some(end) = self.find_cooldown_end(transport_name) else {
            self.state().cooldown_ends.remove(transport_name);

            return Ok(CooldownStatus::inactive());
        };

        DatePoint::create_from_timestamp(end)
            .map(|end| CooldownStatus::until(end.into_inner()))
            .map_err(|error| thrown("DateRangeError", error.to_string()))
    }

    fn record_success(&self, transport_name: &str, _envelope: &Envelope) -> Result<()> {
        self.state().failure_counts.remove(transport_name);
        Ok(())
    }

    fn record_failure(
        &self,
        transport_name: &str,
        _envelope: Option<&Envelope>,
        throwable: &Throwable,
    ) -> Result<()> {
        if throwable.is_a(REJECT_REDELIVERED_MESSAGE_EXCEPTION)
            || RetryDecider::decide_from_exception(throwable) == Some(false)
            || self.find_cooldown_end(transport_name).is_some()
        {
            return Ok(());
        }

        let failure_count = {
            let mut state = self.state();
            let count = state
                .failure_counts
                .entry(transport_name.to_owned())
                .or_insert(0);
            *count += 1;
            *count
        };

        if failure_count < self.failure_threshold {
            return Ok(());
        }

        let delay = self.get_delay(failure_count - self.failure_threshold, throwable)?;
        if delay <= 0 {
            return Ok(());
        }

        #[expect(clippy::cast_precision_loss, reason = "PHP's int / int")]
        let end = self.now() + delay as f64 / 1000.0;
        self.state()
            .cooldown_ends
            .insert(transport_name.to_owned(), end);

        if let Some(logger) = &self.logger {
            logger.warning(
                "Transport {transport} cools down for {delay} ms after {count} failure(s) in a row.",
                context([
                    ("transport", Value::from(transport_name)),
                    ("delay", Value::Int(delay)),
                    ("count", Value::Int(failure_count)),
                ]),
            );
        }
        Ok(())
    }
}
