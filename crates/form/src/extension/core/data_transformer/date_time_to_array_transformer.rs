//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateTimeToArrayTransformer.php.
//!
//! The text of the date gets two-digit months, days and times: php-date's
//! parser does not read one-digit fields (PHP reads them as the same
//! date).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateTimeToArrayTransformer.php

use php_date::DateTimeImmutable;
use php_value::{Key, PhpArray, Value};

use super::base_date_time_transformer::{
    BaseDateTimeTransformer, checkdate, date_time_interface, date_time_object,
    transformation_failed,
};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php::string_cast;

/// The fields and their `format()` characters, in the order of the result.
const FIELDS: [(&str, &str); 6] = [
    ("year", "Y"),
    ("month", "m"),
    ("day", "d"),
    ("hour", "H"),
    ("minute", "i"),
    ("second", "s"),
];

/// `DateTimeToArrayTransformer`: a date and an array of its fields.
#[derive(Debug, Clone)]
pub struct DateTimeToArrayTransformer {
    base: BaseDateTimeTransformer,
    fields: Vec<String>,
    pad: bool,
    reference_date: DateTimeImmutable,
}

impl DateTimeToArrayTransformer {
    /// `new DateTimeToArrayTransformer($inputTimezone, $outputTimezone,
    /// $fields, $pad, $referenceDate)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when a time zone is not valid.
    pub fn new(
        input_timezone: Option<&str>,
        output_timezone: Option<&str>,
        fields: Option<Vec<String>>,
        pad: bool,
        reference_date: Option<DateTimeImmutable>,
    ) -> Result<Self, Error> {
        let base = BaseDateTimeTransformer::new(input_timezone, output_timezone)?;
        let fields =
            fields.unwrap_or_else(|| FIELDS.iter().map(|(name, _)| (*name).to_owned()).collect());
        let reference_date = match reference_date {
            Some(date) => date,
            None => DateTimeImmutable::new("1970-01-01 00:00:00", None)
                .map_err(|e| super::base_date_time_transformer::date_error(&e))?,
        };
        Ok(Self {
            base,
            fields,
            pad,
            reference_date,
        })
    }

    /// `array_intersect_key($values, array_flip($this->fields))`.
    fn intersect(&self, value: impl Fn(&str) -> Value) -> PhpArray {
        let mut result = PhpArray::new();
        for (name, format) in FIELDS {
            if self.fields.iter().any(|field| field == name) {
                result.insert(Key::from(name), value(format));
            }
        }
        result
    }
}

/// `isset($value[$field])`: the value, unless missing or `null`.
fn isset<'a>(value: &'a PhpArray, field: &str) -> Option<&'a Value> {
    value.get(&Key::from(field)).filter(|v| !v.is_null())
}

/// `ctype_digit((string) $value)`.
fn ctype_digit(value: &Value) -> Result<bool, Error> {
    let string = string_cast(value)?;
    let bytes = string.as_bytes();
    Ok(!bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit))
}

/// `empty($value[$field])`.
fn empty(value: &PhpArray, field: &str) -> bool {
    value.get(&Key::from(field)).is_none_or(|v| !v.is_truthy())
}

/// A field that passed `ctype_digit()` as an integer (PHP's coercion of a
/// digit string; one too large for an integer saturates).
fn digits(value: &PhpArray, field: &str) -> Result<i64, Error> {
    let Some(value) = isset(value, field) else {
        return Ok(0);
    };
    let string = string_cast(value)?;
    Ok(string.as_bytes().iter().fold(0i64, |n, b| {
        n.saturating_mul(10).saturating_add(i64::from(b - b'0'))
    }))
}

/// A one-digit field other than the year with a leading zero: php-date's
/// parser reads two-digit months, days and times only, and PHP reads
/// `2010-2-3 4:5:6` as `2010-02-03 04:05:06`.
fn pad(field: &str, value: &[u8]) -> Vec<u8> {
    match value {
        [digit] if field != "year" && digit.is_ascii_digit() => vec![b'0', *digit],
        _ => value.to_vec(),
    }
}

impl DataTransformerInterface for DateTimeToArrayTransformer {
    fn transform(&self, date_time: &Value) -> Result<Value, Error> {
        if date_time.is_null() {
            return Ok(Value::from(self.intersect(|_| Value::from(""))));
        }

        let date_time = self.base.to_output(date_time_interface(date_time)?)?;

        let pad = self.pad;
        Ok(Value::from(self.intersect(|format| {
            let entry = date_time.format(format);
            if pad {
                return Value::from(entry);
            }
            // remove leading zeros
            let trimmed = entry.trim_start_matches('0');
            Value::from(if trimmed.is_empty() { "0" } else { trimmed })
        })))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        if value.is_null() {
            return Ok(Value::Null);
        }

        let Value::Array(value) = value else {
            return Err(Error::transformation_failed("Expected an array."));
        };

        let mut imploded = Vec::new();
        for (_, item) in value.iter() {
            imploded.extend_from_slice(string_cast(item)?.as_bytes());
        }
        if imploded.is_empty() {
            return Ok(Value::Null);
        }

        let empty_fields: Vec<&str> = self
            .fields
            .iter()
            .filter(|field| isset(value, field).is_none())
            .map(String::as_str)
            .collect();

        if !empty_fields.is_empty() {
            return Err(Error::transformation_failed(format!(
                "The fields \"{}\" should not be empty.",
                empty_fields.join("\", \"")
            )));
        }

        for (field, message) in [
            ("month", "This month is invalid."),
            ("day", "This day is invalid."),
            ("year", "This year is invalid."),
        ] {
            if let Some(item) = isset(value, field)
                && !ctype_digit(item)?
            {
                return Err(Error::transformation_failed(message));
            }
        }

        if !empty(value, "month")
            && !empty(value, "day")
            && !empty(value, "year")
            && !checkdate(
                digits(value, "month")?,
                digits(value, "day")?,
                digits(value, "year")?,
            )
        {
            return Err(Error::transformation_failed("This is an invalid date."));
        }

        for (field, message) in [
            ("hour", "This hour is invalid."),
            ("minute", "This minute is invalid."),
            ("second", "This second is invalid."),
        ] {
            if let Some(item) = isset(value, field)
                && !ctype_digit(item)?
            {
                return Err(Error::transformation_failed(message));
            }
        }

        let reference = &self.reference_date;
        let mut parts = Vec::with_capacity(6);
        for (field, format) in FIELDS {
            let part = match (field, isset(value, field)) {
                ("year" | "month" | "day", _) if empty(value, field) => {
                    reference.format(format).into_bytes()
                }
                (_, Some(item)) => pad(field, string_cast(item)?.as_bytes()),
                (_, None) => reference.format(format).into_bytes(),
            };
            parts.push(part);
        }
        let text = format!(
            "{}-{}-{} {}:{}:{}",
            String::from_utf8_lossy(&parts[0]),
            String::from_utf8_lossy(&parts[1]),
            String::from_utf8_lossy(&parts[2]),
            String::from_utf8_lossy(&parts[3]),
            String::from_utf8_lossy(&parts[4]),
            String::from_utf8_lossy(&parts[5]),
        );

        let mut date_time = DateTimeImmutable::new(&text, Some(&self.base.output_zone()?))
            .map_err(|e| transformation_failed(&e))?;

        if self.base.zones_differ() {
            date_time = date_time.set_timezone(&self.base.input_zone()?);
        }

        Ok(date_time_object(date_time))
    }
}
