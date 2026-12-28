//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\BaseDateTimeTransformer.php,
//! with the date helpers the date transformers share.
//!
//! Dates are php-date's objects: `DateTimeImmutable`, and the mutable
//! `DateTime` that the transformers return
//! ([`php2rs_compatibility_tools::date::object::DateTime`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/BaseDateTimeTransformer.php

use php2rs_compatibility_tools::date::object::{DateTime, date_of, thrown};
use php2rs_compatibility_tools::date::{
    DateError, DateTimeImmutable, DateTimeZone, date_default_timezone_get,
};
use php2rs_compatibility_tools::value::Value;

use crate::exception::{Class, Error};

/// `BaseDateTimeTransformer`: the input and output time zones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseDateTimeTransformer {
    /// `$inputTimezone`.
    pub input_timezone: String,
    /// `$outputTimezone`.
    pub output_timezone: String,
}

impl BaseDateTimeTransformer {
    /// `new BaseDateTimeTransformer($inputTimezone, $outputTimezone)`:
    /// `null` (or another empty value) is `date_default_timezone_get()`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when a time zone is not valid.
    pub fn new(input_timezone: Option<&str>, output_timezone: Option<&str>) -> Result<Self, Error> {
        let input_timezone = or_default(input_timezone);
        let output_timezone = or_default(output_timezone);

        // Check if input and output timezones are valid
        check_zone(&input_timezone, "Input")?;
        check_zone(&output_timezone, "Output")?;

        Ok(Self {
            input_timezone,
            output_timezone,
        })
    }

    /// `new \DateTimeZone($this->inputTimezone)`.
    pub(crate) fn input_zone(&self) -> Result<DateTimeZone, Error> {
        zone(&self.input_timezone)
    }

    /// `new \DateTimeZone($this->outputTimezone)`.
    pub(crate) fn output_zone(&self) -> Result<DateTimeZone, Error> {
        zone(&self.output_timezone)
    }

    /// `$this->inputTimezone !== $this->outputTimezone`.
    pub(crate) fn zones_differ(&self) -> bool {
        self.input_timezone != self.output_timezone
    }

    /// `\DateTimeImmutable::createFromInterface($dateTime)->setTimezone(new
    /// \DateTimeZone($this->outputTimezone))` when the zones differ.
    pub(crate) fn to_output(
        &self,
        date_time: DateTimeImmutable,
    ) -> Result<DateTimeImmutable, Error> {
        if self.zones_differ() {
            return Ok(date_time.set_timezone(&self.output_zone()?));
        }
        Ok(date_time)
    }

    /// `$dateTime->setTimezone(new \DateTimeZone($this->inputTimezone))`
    /// when its zone is another one.
    pub(crate) fn to_input(
        &self,
        date_time: DateTimeImmutable,
    ) -> Result<DateTimeImmutable, Error> {
        if self.input_timezone == date_time.get_timezone().get_name() {
            return Ok(date_time);
        }
        Ok(date_time.set_timezone(&self.input_zone()?))
    }
}

/// `$timezone ?: date_default_timezone_get()`.
fn or_default(timezone: Option<&str>) -> String {
    match timezone {
        Some(timezone) if !timezone.is_empty() && timezone != "0" => timezone.to_owned(),
        _ => date_default_timezone_get().get_name(),
    }
}

/// `new \DateTimeZone($timezone)` in the constructor.
fn check_zone(timezone: &str, which: &str) -> Result<(), Error> {
    DateTimeZone::new(timezone).map(drop).map_err(|e| {
        Error::new(
            Class::InvalidArgument,
            format!("{which} timezone is invalid: \"{timezone}\"."),
        )
        .with_previous(date_error(&e))
    })
}

/// `new \DateTimeZone($timezone)` of a zone the constructor checked.
fn zone(timezone: &str) -> Result<DateTimeZone, Error> {
    DateTimeZone::new(timezone).map_err(|e| date_error(&e))
}

/// A php-date error as the exception PHP throws.
pub(crate) fn date_error(error: &DateError) -> Error {
    Error::php(thrown(error))
}

/// `new TransformationFailedException($e->getMessage(), $e->getCode(),
/// $e)` for a date exception.
pub(crate) fn transformation_failed(error: &DateError) -> Error {
    Error::transformation_failed(error.message()).with_previous(date_error(error))
}

/// `$value instanceof \DateTimeInterface`: the date it holds.
pub(crate) fn date_time_interface(value: &Value) -> Result<DateTimeImmutable, Error> {
    date_of(value).ok_or_else(|| Error::transformation_failed("Expected a \\DateTimeInterface."))
}

/// A new mutable `\DateTime` object.
pub(crate) fn date_time_object(date_time: DateTimeImmutable) -> Value {
    DateTime::object(date_time)
}

/// `checkdate($month, $day, $year)`.
pub(crate) fn checkdate(month: i64, day: i64, year: i64) -> bool {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=32767).contains(&year) && (1..=days).contains(&day)
}

/// The shared steps of `reverseTransform()` in the RFC 3339 and HTML5
/// transformers: the text matches `pattern` (its groups are year, month
/// and day), becomes `new \DateTime($text, $zone)` and names a date that
/// exists.
pub(crate) fn local_date_time(
    text: &[u8],
    pattern: &[u8],
    zone: Option<&DateTimeZone>,
) -> Result<DateTimeImmutable, Error> {
    let shown = String::from_utf8_lossy(text);
    let pcre_error = |message: String| {
        Error::php(php2rs_compatibility_tools::value::Thrown::new(
            "Error", message, 0,
        ))
    };
    let matches = php2rs_compatibility_tools::regex::Pcre::new(pattern)
        .map_err(|e| pcre_error(e.to_string()))?
        .captures_from(text, 0)
        .map_err(|e| pcre_error(e.0))?;
    let Some(matches) = matches else {
        return Err(Error::transformation_failed(format!(
            "The date \"{shown}\" is not a valid date."
        )));
    };
    let group = |i: usize| {
        matches
            .get(i)
            .copied()
            .flatten()
            .and_then(|(start, end)| text.get(start..end))
            .map_or_else(String::new, |m| String::from_utf8_lossy(m).into_owned())
    };
    let (year, month, day) = (group(1), group(2), group(3));

    let date_time = DateTimeImmutable::new(&shown, zone).map_err(|e| transformation_failed(&e))?;

    let number = |text: &str| text.parse::<i64>().unwrap_or(0);
    if !checkdate(number(&month), number(&day), number(&year)) {
        return Err(Error::transformation_failed(format!(
            "The date \"{year}-{month}-{day}\" is not a valid date."
        )));
    }

    Ok(date_time)
}
