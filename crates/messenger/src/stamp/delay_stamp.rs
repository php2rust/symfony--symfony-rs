//! Port of Symfony\Component\Messenger\Stamp\DelayStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/DelayStamp.php

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_clock::php::{DateError, DateTimeImmutable, DateTimeZone};
use symfony_clock::{Clock, TimeZoneInput};

use super::simple::assign;
use super::{StampInterface, private_properties, stamp_instance_of};
use crate::transport::serialization::classes::{declared, uninitialized};

/// Delay the message by a number of milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelayStamp {
    delay: i64,
}

impl DelayStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Stamp\\DelayStamp";

    /// `new DelayStamp($delay)`.
    pub const fn new(delay: i64) -> Self {
        Self { delay }
    }

    /// `getDelay()`.
    pub const fn get_delay(&self) -> i64 {
        self.delay
    }

    /// `DelayStamp::delayFor($interval)`: from now (the global clock, in
    /// UTC) to now plus the interval.
    ///
    /// # Errors
    ///
    /// php-date's error for a date it does not compute.
    pub fn delay_for(interval: &DateInterval) -> Result<Self, DateError> {
        let clock = Clock::get().with_time_zone(TimeZoneInput::Zone(DateTimeZone::utc()))?;
        let now = clock.now();
        Ok(Self::new(Self::get_milliseconds(&now, &now.add(interval)?)))
    }

    /// `DelayStamp::delayUntil($dateTime)`.
    pub fn delay_until(date_time: &DateTimeImmutable) -> Self {
        Self::new(Self::get_milliseconds(&Clock::get().now(), date_time))
    }

    /// `(int) round(($to - $from) * 1000 + (us($to) - us($from)) / 1000)`.
    fn get_milliseconds(from: &DateTimeImmutable, to: &DateTimeImmutable) -> i64 {
        let seconds = to.get_timestamp() - from.get_timestamp();
        let micros = microseconds(to) - microseconds(from);
        #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
        let milliseconds = (seconds * 1000) as f64 + micros as f64 / 1000.0;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "PHP's (int) of a rounded float"
        )]
        let rounded = milliseconds.round() as i64;
        rounded
    }
}

/// `(int) $date->format('u')`.
fn microseconds(date: &DateTimeImmutable) -> i64 {
    date.format("u").parse().unwrap_or(0)
}

impl DelayStamp {
    /// The stamp `unserialize()` rebuilds: `int $delay`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError`, or an `Error` when the data did not set it.
    pub fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let mut delay = None;
        for (name, value) in declared(properties, Self::CLASS) {
            if name == "delay" {
                delay = Some(assign(Self::CLASS, "delay", &value)?);
            }
        }
        Ok(Self::new(
            delay.ok_or_else(|| uninitialized(Self::CLASS, "delay"))?,
        ))
    }
}

impl PhpObject for DelayStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn methods(&self) -> Vec<String> {
        crate::stamp::getter_names(self)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        crate::stamp::call_getter(self, name)
    }

    fn properties(&self) -> PhpArray {
        private_properties(Self::CLASS, vec![("delay", Value::Int(self.delay))])
    }

    fn instance_of(&self, class: &str) -> bool {
        stamp_instance_of(class, false)
    }
}

impl StampInterface for DelayStamp {}
