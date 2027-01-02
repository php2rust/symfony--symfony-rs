//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateTimeToRfc3339Transformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateTimeToRfc3339Transformer.php

use php2rs_compatibility_tools::value::Value;

use super::base_date_time_transformer::{
    BaseDateTimeTransformer, date_time_interface, date_time_object, local_date_time,
};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `DateTimeToRfc3339Transformer`: a date and its RFC 3339 text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateTimeToRfc3339Transformer {
    base: BaseDateTimeTransformer,
}

impl DateTimeToRfc3339Transformer {
    /// `new DateTimeToRfc3339Transformer($inputTimezone, $outputTimezone)`.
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

/// `'/^(\d{4})-(\d{2})-(\d{2})T(?:[01]\d|2[0-3]):\d{2}(?::\d{2})?(?:\.\d+)?(?:Z|(?:(?:\+|-)\d{2}:\d{2}))$/'`.
const PATTERN: &[u8] =
    br"/^(\d{4})-(\d{2})-(\d{2})T(?:[01]\d|2[0-3]):\d{2}(?::\d{2})?(?:\.\d+)?(?:Z|(?:(?:\+|-)\d{2}:\d{2}))$/";

impl DataTransformerInterface for DateTimeToRfc3339Transformer {
    fn transform(&self, date_time: &Value) -> Result<Value, Error> {
        if date_time.is_null() {
            return Ok(Value::from(""));
        }

        let date_time = self.base.to_output(date_time_interface(date_time)?)?;

        let formatted = date_time.format("c");
        Ok(Value::from(match formatted.strip_suffix("+00:00") {
            Some(start) => format!("{start}Z"),
            None => formatted,
        }))
    }

    fn reverse_transform(&self, rfc3339: &Value) -> Result<Value, Error> {
        let Value::String(rfc3339) = rfc3339 else {
            return Err(Error::transformation_failed("Expected a string."));
        };

        if rfc3339.as_bytes().is_empty() {
            return Ok(Value::Null);
        }

        let date_time = local_date_time(rfc3339.as_bytes(), PATTERN, None)?;

        self.base.to_input(date_time).map(date_time_object)
    }
}
