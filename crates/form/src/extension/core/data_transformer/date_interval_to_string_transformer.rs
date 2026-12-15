//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateIntervalToStringTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateIntervalToStringTransformer.php

use php_pcre::Pcre;
use php_value::{Thrown, Value};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php;

/// `DateIntervalToStringTransformer`: a `DateInterval` as an ISO 8601
/// duration string.
#[derive(Debug, Clone)]
pub struct DateIntervalToStringTransformer {
    format: String,
}

impl Default for DateIntervalToStringTransformer {
    /// `new DateIntervalToStringTransformer()`.
    fn default() -> Self {
        Self::new("P%yY%mM%dDT%hH%iM%sS")
    }
}

/// A PCRE error as PHP's `Error`.
fn pcre_error(e: &impl std::fmt::Display) -> Error {
    Error::php(Thrown::new("Error", e.to_string(), 0))
}

/// `preg_match($pattern, $subject)`.
fn preg_match(pattern: &[u8], subject: &[u8]) -> Result<bool, Error> {
    Pcre::new(pattern)
        .map_err(|e| pcre_error(&e))?
        .is_match(subject)
        .map_err(|e| pcre_error(&e))
}

impl DateIntervalToStringTransformer {
    /// `new DateIntervalToStringTransformer($format)`.
    #[must_use]
    pub fn new(format: &str) -> Self {
        Self {
            format: format.to_owned(),
        }
    }

    /// `isISO8601($string)`.
    fn is_iso8601(string: &[u8]) -> Result<bool, Error> {
        preg_match(
            br"/^P(?=\w*(?:\d|%\w))(?:\d+Y|%[yY]Y)?(?:\d+M|%[mM]M)?(?:(?:\d+D|%[dD]D)|(?:\d+W|%[wW]W))?(?:T(?:\d+H|[hH]H)?(?:\d+M|[iI]M)?(?:\d+S|[sS]S)?)?$/",
            string,
        )
    }
}

impl DataTransformerInterface for DateIntervalToStringTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        if matches!(value, Value::Null) {
            return Ok(Value::from(""));
        }
        let Some(interval) = php::date_interval_of(value) else {
            return Err(Error::unexpected_type(value, "DateInterval"));
        };

        Ok(Value::from(interval.format(&self.format)))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let value = match value {
            Value::Null => return Ok(Value::Null),
            Value::String(value) => value,
            _ => return Err(Error::unexpected_type(value, "string")),
        };
        if value.is_empty() {
            return Ok(Value::Null);
        }
        if !Self::is_iso8601(value.as_bytes())? {
            return Err(Error::transformation_failed(
                "Non ISO 8601 date strings are not supported yet.",
            ));
        }
        let mut value_pattern = b"/^".to_vec();
        value_pattern.extend(
            Pcre::new(br"/%([yYmMdDhHiIsSwW])(\w)/")
                .map_err(|e| pcre_error(&e))?
                .replace(self.format.as_bytes(), br"(?P<$1>\d+)$2")
                .map_err(|e| pcre_error(&e))?,
        );
        value_pattern.extend_from_slice(b"$/");
        if !preg_match(&value_pattern, value.as_bytes())? {
            return Err(Error::transformation_failed(format!(
                "Value \"{}\" contains intervals not accepted by format \"{}\".",
                value.to_string_lossy(),
                self.format
            )));
        }
        let date_interval = php::new_date_interval(value.as_bytes())
            .map_err(|e| Error::transformation_failed(e.message.clone()).with_previous(e))?;

        Ok(Value::new_object(date_interval))
    }
}
