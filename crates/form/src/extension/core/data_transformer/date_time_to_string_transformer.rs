//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateTimeToStringTransformer.php.
//!
//! Strings are parsed with php-date's `createFromFormat()`, which reads
//! fewer format characters than PHP's (a format it cannot read fails the
//! transformation) and keeps no warnings when it gives a date.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateTimeToStringTransformer.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, FormatError};
use php2rs_compatibility_tools::value::Value;

use super::base_date_time_transformer::{
    BaseDateTimeTransformer, date_time_interface, date_time_object, transformation_failed,
};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `DateTimeToStringTransformer`: a date and its text in a format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateTimeToStringTransformer {
    base: BaseDateTimeTransformer,
    /// Format used for generating strings.
    generate_format: String,
    /// Format used for parsing strings.
    parse_format: String,
}

impl DateTimeToStringTransformer {
    /// `new DateTimeToStringTransformer($inputTimezone, $outputTimezone,
    /// $format, $parseFormat)`; the format defaults to `Y-m-d H:i:s`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when a time zone is not valid.
    pub fn new(
        input_timezone: Option<&str>,
        output_timezone: Option<&str>,
        format: Option<&str>,
        parse_format: Option<&str>,
    ) -> Result<Self, Error> {
        let base = BaseDateTimeTransformer::new(input_timezone, output_timezone)?;
        let generate_format = format.unwrap_or("Y-m-d H:i:s").to_owned();
        let mut parse_format = parse_format.unwrap_or(&generate_format).to_owned();

        // The character "|" in the format makes sure that the parts of a date
        // that are *not* specified in the format are reset to the corresponding
        // values from 1970-01-01 00:00:00 instead of the current time.
        if !parse_format.contains('|') {
            parse_format.push('|');
        }

        Ok(Self {
            base,
            generate_format,
            parse_format,
        })
    }
}

impl DataTransformerInterface for DateTimeToStringTransformer {
    fn transform(&self, date_time: &Value) -> Result<Value, Error> {
        if date_time.is_null() {
            return Ok(Value::from(""));
        }

        let date_time = date_time_interface(date_time)?.set_timezone(&self.base.output_zone()?);

        Ok(Value::from(date_time.format(&self.generate_format)))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let value = match value {
            Value::Null => return Ok(Value::Null),
            Value::String(value) if value.is_empty() => return Ok(Value::Null),
            Value::String(value) => value,
            _ => return Err(Error::transformation_failed("Expected a string.")),
        };

        if value.as_bytes().contains(&0) {
            return Err(Error::transformation_failed("Null bytes not allowed."));
        }

        let text = String::from_utf8_lossy(value.as_bytes());
        let output_tz = self.base.output_zone()?;
        let mut date_time = match DateTimeImmutable::create_from_format(
            &self.parse_format,
            &text,
            Some(&output_tz),
        ) {
            Ok(date_time) => date_time,
            Err(FormatError::Failed(last_errors)) => {
                let messages: Vec<String> = last_errors
                    .warnings
                    .into_values()
                    .chain(last_errors.errors.into_values())
                    .collect();
                return Err(Error::transformation_failed(messages.join(", ")));
            }
            Err(FormatError::Date(error)) => return Err(transformation_failed(&error)),
        };

        if self.base.zones_differ() {
            date_time = date_time.set_timezone(&self.base.input_zone()?);
        }

        Ok(date_time_object(date_time))
    }
}
