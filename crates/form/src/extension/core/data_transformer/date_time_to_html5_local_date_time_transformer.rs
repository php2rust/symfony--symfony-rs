//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateTimeToHtml5LocalDateTimeTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateTimeToHtml5LocalDateTimeTransformer.php

use php2rs_compatibility_tools::value::Value;

use super::base_date_time_transformer::{
    BaseDateTimeTransformer, date_time_interface, date_time_object, local_date_time,
};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `HTML5_FORMAT`.
pub const HTML5_FORMAT: &str = "Y-m-d\\TH:i:s";
/// `HTML5_FORMAT_NO_SECONDS`.
pub const HTML5_FORMAT_NO_SECONDS: &str = "Y-m-d\\TH:i";

/// The pattern of a submitted date. To maintain backwards compatibility,
/// RFC 3339 dates with a timezone offset are accepted too.
const PATTERN: &[u8] =
    br"/^(\d{4})-(\d{2})-(\d{2})[T ]\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:Z|[+-]\d{2}:?\d{2})?$/";

/// `DateTimeToHtml5LocalDateTimeTransformer`: a date and the value of an
/// HTML5 `datetime-local` input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateTimeToHtml5LocalDateTimeTransformer {
    base: BaseDateTimeTransformer,
    with_seconds: bool,
}

impl DateTimeToHtml5LocalDateTimeTransformer {
    /// `new DateTimeToHtml5LocalDateTimeTransformer($inputTimezone,
    /// $outputTimezone, $withSeconds)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when a time zone is not valid.
    pub fn new(
        input_timezone: Option<&str>,
        output_timezone: Option<&str>,
        with_seconds: bool,
    ) -> Result<Self, Error> {
        Ok(Self {
            base: BaseDateTimeTransformer::new(input_timezone, output_timezone)?,
            with_seconds,
        })
    }
}

impl DataTransformerInterface for DateTimeToHtml5LocalDateTimeTransformer {
    fn transform(&self, date_time: &Value) -> Result<Value, Error> {
        if date_time.is_null() {
            return Ok(Value::from(""));
        }

        let date_time = self.base.to_output(date_time_interface(date_time)?)?;

        Ok(Value::from(date_time.format(if self.with_seconds {
            HTML5_FORMAT
        } else {
            HTML5_FORMAT_NO_SECONDS
        })))
    }

    fn reverse_transform(&self, date_time_local: &Value) -> Result<Value, Error> {
        let Value::String(date_time_local) = date_time_local else {
            return Err(Error::transformation_failed("Expected a string."));
        };

        if date_time_local.as_bytes().is_empty() {
            return Ok(Value::Null);
        }

        let output_zone = self.base.output_zone()?;
        let date_time = local_date_time(date_time_local.as_bytes(), PATTERN, Some(&output_zone))?;

        // DateTime silently rolls hour 24 and second 60 over, and moves local times skipped by a daylight saving change forward
        let text = date_time_local.to_string_lossy();
        let submitted: String = text.chars().take(16).collect();
        if date_time.format(HTML5_FORMAT_NO_SECONDS) != submitted.replace(' ', "T") {
            return Err(Error::transformation_failed(format!(
                "The date \"{text}\" is not a valid date."
            )));
        }

        self.base.to_input(date_time).map(date_time_object)
    }
}
