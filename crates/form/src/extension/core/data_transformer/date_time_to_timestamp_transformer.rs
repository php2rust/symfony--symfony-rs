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

/// `$value` as the `int $timestamp` of `setTimestamp()` (without strict
/// types) when it is numeric.
///
/// # Errors
///
/// The `\TypeError` for a number that no integer can hold, as a
/// `TransformationFailedException`.
fn timestamp(value: &Value) -> Result<Option<i64>, Error> {
    let number = match value {
        Value::Int(i) => return Ok(Some(*i)),
        Value::Float(f) => *f,
        Value::String(s)
            if php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()) =>
        {
            let text = s.to_string_lossy();
            let text = text.trim();
            if let Ok(number) = text.parse() {
                return Ok(Some(number));
            }
            text.parse().unwrap_or(f64::NAN)
        }
        _ => return Ok(None),
    };
    #[expect(
        clippy::cast_possible_truncation,
        reason = "PHP's float to int conversion truncates, and the range is checked"
    )]
    if (-TWO_POW_63..TWO_POW_63).contains(&number) {
        Ok(Some(number.trunc() as i64))
    } else {
        Err(Error::transformation_failed(format!(
            "DateTime::setTimestamp(): Argument #1 ($timestamp) must be of type int, {} given",
            value.debug_type()
        )))
    }
}

/// The first float above PHP's integers.
const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;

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

        let Some(timestamp) = timestamp(value)? else {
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
