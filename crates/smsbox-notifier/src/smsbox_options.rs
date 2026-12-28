//! Port of Symfony\Component\Notifier\Bridge\Smsbox\SmsboxOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsbox-notifier SmsboxOptions.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_clock::{Clock, SharedClock};
use symfony_intl::Countries;
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::{Error, Result};

use crate::enums::{Charset, Day, Encoding, Mode, Strategy, Udh};

/// `final class SmsboxOptions implements MessageOptionsInterface`.
///
/// PHP keeps the `dateTime()` object in `$options['dateTime']`; a PHP
/// array here holds values only, so it is kept beside the array (see
/// [`Self::get_date_time`]) and `to_array()` leaves it out.
#[derive(Debug, Clone)]
pub struct SmsboxOptions {
    options: PhpArray,
    date_time: Option<DateTimeImmutable>,
    clock: SharedClock,
}

impl Default for SmsboxOptions {
    fn default() -> Self {
        Self::new(PhpArray::new(), None)
    }
}

/// The error of mixing `dateTime()` with `date()`/`hour()`.
fn either_error() -> Error {
    Error::invalid_argument(format!(
        "Either {0}::dateTime() or {0}::date() and {0}::hour() must be called, but not both.",
        SmsboxOptions::CLASS
    ))
}

/// `throw new \DateMalformedStringException($message)`.
fn date_malformed(message: &str) -> Error {
    Error::other(
        vec![
            "DateMalformedStringException".to_owned(),
            "DateException".to_owned(),
            "Exception".to_owned(),
            "Throwable".to_owned(),
        ],
        message,
    )
}

impl SmsboxOptions {
    /// `SmsboxOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Smsbox\\SmsboxOptions";

    /// `new SmsboxOptions($options, $clock)`; the clock is `Clock::get()`
    /// when none is given.
    #[must_use]
    pub fn new(options: PhpArray, clock: Option<SharedClock>) -> Self {
        Self {
            options,
            date_time: None,
            clock: clock.unwrap_or_else(Clock::get),
        }
    }

    /// `$options['dateTime']`: the date `dateTime()` set, in the
    /// Europe/Paris time zone.
    #[must_use]
    pub const fn get_date_time(&self) -> Option<&DateTimeImmutable> {
        self.date_time.as_ref()
    }

    fn set(mut self, key: &str, value: Value) -> Self {
        self.options.insert(key, value);
        self
    }

    fn has(&self, key: &str) -> bool {
        self.options
            .get(&key.into())
            .is_some_and(|value| !value.is_null())
    }

    /// `mode($mode)`.
    #[must_use]
    pub fn mode(self, mode: Mode) -> Self {
        self.set("mode", Value::from(mode.value()))
    }

    /// `strategy($strategy)`.
    #[must_use]
    pub fn strategy(self, strategy: Strategy) -> Self {
        self.set("strategy", Value::Int(strategy.value()))
    }

    /// `date($date)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` after `dateTime()`;
    /// `\DateMalformedStringException` when the date is not DD/MM/YYYY.
    pub fn date(self, date: &str) -> Result<Self> {
        if self.date_time.is_some() {
            return Err(either_error());
        }
        if DateTimeImmutable::create_from_format("d/m/Y", date, None).is_err() {
            return Err(date_malformed("The date must be in DD/MM/YYYY format."));
        }

        Ok(self.set("date", Value::from(date)))
    }

    /// `hour($hour)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` after `dateTime()`;
    /// `\DateMalformedStringException` when the hour is not HH:MM.
    pub fn hour(self, hour: &str) -> Result<Self> {
        if self.date_time.is_some() {
            return Err(either_error());
        }
        if DateTimeImmutable::create_from_format("H:i", hour, None).is_err() {
            return Err(date_malformed("Hour must be in HH:MM format."));
        }

        Ok(self.set("heure", Value::from(hour)))
    }

    /// `dateTime($dateTime)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` after `date()` or `hour()`, or when
    /// the date is in the past.
    pub fn date_time(mut self, date_time: &DateTimeImmutable) -> Result<Self> {
        if self.has("date") || self.has("heure") {
            return Err(either_error());
        }
        if *date_time < self.clock.now() {
            return Err(Error::invalid_argument(
                "The given DateTime must be greater to the current date.",
            ));
        }

        let zone = DateTimeZone::new("Europe/Paris").map_err(|e| Error::runtime(e.to_string()))?;
        self.date_time = Some(date_time.set_timezone(&zone));
        Ok(self)
    }

    /// `destIso($isoCode)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an unknown country code.
    pub fn dest_iso(self, iso_code: &str) -> Result<Self> {
        let exists = Countries::exists(iso_code).map_err(|e| Error::runtime(e.to_string()))?;
        if !exists {
            return Err(Error::invalid_argument(format!(
                "The country code \"{iso_code}\" is not valid."
            )));
        }

        Ok(self.set("dest_iso", Value::from(iso_code)))
    }

    /// `variable($variable)`.
    #[must_use]
    pub fn variable(self, variable: PhpArray) -> Self {
        self.set("variable", Value::Array(variable))
    }

    /// `coding($encoding)`.
    #[must_use]
    pub fn coding(self, encoding: Encoding) -> Self {
        self.set("coding", Value::from(encoding.value()))
    }

    /// `charset($charset)`.
    #[must_use]
    pub fn charset(self, charset: Charset) -> Self {
        self.set("charset", Value::from(charset.value()))
    }

    /// `udh($udh)`.
    #[must_use]
    pub fn udh(self, udh: Udh) -> Self {
        self.set("udh", Value::Int(udh.value()))
    }

    /// `callback($callback)`.
    #[must_use]
    pub fn callback(self, callback: bool) -> Self {
        self.set("callback", Value::Bool(callback))
    }

    /// `allowVocal($allowVocal)`.
    #[must_use]
    pub fn allow_vocal(self, allow_vocal: bool) -> Self {
        self.set("allow_vocal", Value::Bool(allow_vocal))
    }

    /// `maxParts($maxParts)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` outside 1..=8.
    pub fn max_parts(self, max_parts: i64) -> Result<Self> {
        if !(1..=8).contains(&max_parts) {
            return Err(Error::invalid_argument(format!(
                "The \"max_parts\" option must be an integer between 1 and 8, got \"{max_parts}\"."
            )));
        }

        Ok(self.set("max_parts", Value::Int(max_parts)))
    }

    /// `validity($validity)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` outside 5..=1440.
    pub fn validity(self, validity: i64) -> Result<Self> {
        if !(5..=1440).contains(&validity) {
            return Err(Error::invalid_argument(format!(
                "The \"validity\" option must be an integer between 5 and 1440, got \"{validity}\"."
            )));
        }

        Ok(self.set("validity", Value::Int(validity)))
    }

    /// `daysMinMax($min, $max)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when `$min` is not before `$max`.
    pub fn days_min_max(self, min: Day, max: Day) -> Result<Self> {
        if !min.is_before_or_equal_to(max) {
            return Err(Error::invalid_argument(
                "The minimum day must be before the maximum day or the same.",
            ));
        }

        Ok(self.set(
            "daysMinMax",
            Value::Array(PhpArray::list([
                Value::Int(min.value()),
                Value::Int(max.value()),
            ])),
        ))
    }

    /// `hoursMinMax($min, $max)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a negative minimum, a minimum after
    /// the maximum, or a maximum after 23.
    pub fn hours_min_max(self, min: i64, max: i64) -> Result<Self> {
        if min < 0 || min > max {
            return Err(Error::invalid_argument(
                "The minimum hour must be greater than 0 and lower than the maximum hour.",
            ));
        }
        if max > 23 {
            return Err(Error::invalid_argument(
                "The maximum hour must be lower or equal to 23.",
            ));
        }

        Ok(self.set(
            "hoursMinMax",
            Value::Array(PhpArray::list([Value::Int(min), Value::Int(max)])),
        ))
    }

    /// `sender($sender)`.
    #[must_use]
    pub fn sender(self, sender: &str) -> Self {
        self.set("sender", Value::from(sender))
    }
}

impl MessageOptionsInterface for SmsboxOptions {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }

    fn recipient_id(&self) -> Option<String> {
        None
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
