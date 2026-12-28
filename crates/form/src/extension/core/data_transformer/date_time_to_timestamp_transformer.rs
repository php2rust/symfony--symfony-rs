//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateTimeToTimestampTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateTimeToTimestampTransformer.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::Value;

use super::base_date_time_transformer::{
    BaseDateTimeTransformer, date_time_interface, date_time_object,
};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `DateTimeToTimestampTransformer`: a date and its Unix timestamp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateTimeToTimestampTransformer {
    base: BaseDateTimeTransformer,
}

impl DateTimeToTimestampTransformer {
    /// `new DateTimeToTimestampTransformer($inputTimezone, $outputTimezone)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when a time zone is not valid.
    pub fn new(input_timezone: Option<&str>, output_timezone: Option<&str>) -> Result<Self, Error> {
        Ok(Self {
            base: BaseDateTimeTransformer::new(input_timezone, output_timezone)?,
        })
    }
}

/// `(int) $value` of a numeric value (`setTimestamp(int $timestamp)`
/// without strict types).
fn timestamp(value: &Value) -> Option<i64> {
    match value {
        Value::Int(i) => Some(*i),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "PHP's float to int conversion truncates"
        )]
        Value::Float(f) if f.is_finite() => Some(f.trunc() as i64),
        Value::String(s)
            if php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()) =>
        {
            let text = String::from_utf8_lossy(s.as_bytes());
            let text = text.trim();
            text.parse::<i64>().ok().or_else(|| {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "PHP's float to int conversion truncates"
                )]
                text.parse::<f64>()
                    .ok()
                    .filter(|f| f.is_finite())
                    .map(|f| f.trunc() as i64)
            })
        }
        _ => None,
    }
}

impl DataTransformerInterface for DateTimeToTimestampTransformer {
    fn transform(&self, date_time: &Value) -> Result<Value, Error> {
        if date_time.is_null() {
            return Ok(Value::Null);
        }

        Ok(Value::from(date_time_interface(date_time)?.get_timestamp()))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        if value.is_null() {
            return Ok(Value::Null);
        }

        let Some(timestamp) = timestamp(value) else {
            return Err(Error::transformation_failed("Expected a numeric."));
        };

        let mut date_time = DateTimeImmutable::now()
            .set_timezone(&self.base.output_zone()?)
            .set_timestamp(timestamp);

        if self.base.zones_differ() {
            date_time = date_time.set_timezone(&self.base.input_zone()?);
        }

        Ok(date_time_object(date_time))
    }
}
