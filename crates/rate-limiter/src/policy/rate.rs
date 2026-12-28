//! Port of Symfony\Component\RateLimiter\Policy\Rate.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/Rate.php

use std::fmt;

use php2rs_compatibility_tools::date::{DateError, DateTimeImmutable};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString};

use crate::exception::Error;
use crate::php;
use crate::util::time_util;

const MAX_SECONDS: i64 = 2_147_483_647;

/// How fast a token bucket refills: `refill_amount` tokens every
/// `refill_time`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rate {
    refill_time: DateInterval,
    refill_amount: i64,
}

impl Rate {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\Policy\\Rate";

    /// `new Rate($refillTime, $refillAmount = 1)`.
    pub fn new(refill_time: DateInterval, refill_amount: i64) -> Result<Self, Error> {
        if time_util::date_interval_to_seconds(&refill_time)? < 1 {
            return Err(Error::InvalidInterval(
                "The refill interval must be at least one second.".to_owned(),
            ));
        }

        if refill_amount < 1 {
            return Err(Error::InvalidArgument(format!(
                "The refill amount must be a positive integer, \"{refill_amount}\" given."
            )));
        }

        Ok(Self {
            refill_time,
            refill_amount,
        })
    }

    fn per(duration: &str, rate: i64) -> Result<Self, Error> {
        Self::new(interval(duration)?, rate)
    }

    pub fn per_second(rate: i64) -> Result<Self, Error> {
        Self::per("PT1S", rate)
    }

    pub fn per_minute(rate: i64) -> Result<Self, Error> {
        Self::per("PT1M", rate)
    }

    pub fn per_hour(rate: i64) -> Result<Self, Error> {
        Self::per("PT1H", rate)
    }

    pub fn per_day(rate: i64) -> Result<Self, Error> {
        Self::per("P1D", rate)
    }

    pub fn per_month(rate: i64) -> Result<Self, Error> {
        Self::per("P1M", rate)
    }

    pub fn per_year(rate: i64) -> Result<Self, Error> {
        Self::per("P1Y", rate)
    }

    /// `Rate::fromString($string)`: the text of [`Rate`]'s `Display`
    /// (`P0Y0M0DT00H00M15S-10`).
    pub fn from_string(string: &str) -> Result<Self, Error> {
        let (duration, rate) = string.split_once('-').ok_or_else(|| {
            // PHP: "Undefined array key 1", then a null $rate.
            Error::Logic(format!("Cannot read a rate from \"{string}\"."))
        })?;
        let rate = rate
            .trim()
            .parse()
            .map_err(|_| Error::Logic(format!("Cannot read a rate from \"{string}\".")))?;

        Self::new(interval(duration)?, rate)
    }

    /// `calculateTimeForTokens($tokens)`: seconds until `tokens` tokens are
    /// refilled, at most 2147483647.
    pub fn calculate_time_for_tokens(&self, tokens: i64) -> Result<i64, Error> {
        let cycles_required = (php::float(tokens) / php::float(self.refill_amount)).ceil();
        let seconds = php::float(time_util::date_interval_to_seconds(&self.refill_time)?);

        Ok(php::int(
            (seconds * cycles_required).min(php::float(MAX_SECONDS)),
        ))
    }

    /// `calculateNextTokenAvailability()`: now, in PHP's default time
    /// zone, plus the refill time.
    pub fn calculate_next_token_availability(&self) -> Result<DateTimeImmutable, Error> {
        Ok(php::date_in_default_timezone(php::microtime()).add(&self.refill_time)?)
    }

    /// `calculateNewTokensDuringInterval($duration)`.
    pub fn calculate_new_tokens_during_interval(&self, duration: f64) -> Result<i64, Error> {
        let cycle_time = php::float(time_util::date_interval_to_seconds(&self.refill_time)?);
        let cycles = (duration / cycle_time).floor();

        Ok(php::int(cycles * php::float(self.refill_amount)))
    }

    /// `calculateRefillInterval($duration)`.
    pub fn calculate_refill_interval(&self, duration: f64) -> Result<i64, Error> {
        let cycle_time = php::float(time_util::date_interval_to_seconds(&self.refill_time)?);

        Ok(php::int((duration / cycle_time).floor() * cycle_time))
    }
}

/// `new \DateInterval($duration)`.
pub(crate) fn interval(duration: &str) -> Result<DateInterval, Error> {
    match DateInterval::new(duration.as_bytes()) {
        Ok(Ok(interval)) => Ok(interval),
        Ok(Err(message)) => Err(Error::DateMalformedInterval(
            String::from_utf8_lossy(message.as_bytes()).into_owned(),
        )),
        Err(unsupported) => Err(Error::Date(DateError::Unsupported(format!(
            "DateInterval duration not supported by this port: {}",
            unsupported.0
        )))),
    }
}

/// `__toString()`.
impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}-{}",
            self.refill_time.format("P%yY%mM%dDT%HH%iM%sS"),
            self.refill_amount
        )
    }
}

/// A `Rate` is an option value of `RateLimiterFactory` (its `rate`
/// option normalizes to one).
impl PhpObject for Rate {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.to_string()))
    }
}
