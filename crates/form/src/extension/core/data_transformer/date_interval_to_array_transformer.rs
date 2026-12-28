//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateIntervalToArrayTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateIntervalToArrayTransformer.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php;

/// `DateIntervalToArrayTransformer::YEARS`.
pub const YEARS: &str = "years";
/// `DateIntervalToArrayTransformer::MONTHS`.
pub const MONTHS: &str = "months";
/// `DateIntervalToArrayTransformer::DAYS`.
pub const DAYS: &str = "days";
/// `DateIntervalToArrayTransformer::HOURS`.
pub const HOURS: &str = "hours";
/// `DateIntervalToArrayTransformer::MINUTES`.
pub const MINUTES: &str = "minutes";
/// `DateIntervalToArrayTransformer::SECONDS`.
pub const SECONDS: &str = "seconds";
/// `DateIntervalToArrayTransformer::INVERT`.
pub const INVERT: &str = "invert";

/// `AVAILABLE_FIELDS`: each field and its `DateInterval::format()` letter.
const AVAILABLE_FIELDS: [(&str, char); 7] = [
    (YEARS, 'y'),
    (MONTHS, 'm'),
    (DAYS, 'd'),
    (HOURS, 'h'),
    (MINUTES, 'i'),
    (SECONDS, 's'),
    (INVERT, 'r'),
];

/// `DateIntervalToArrayTransformer`: a `DateInterval` as an array of its
/// parts.
#[derive(Debug, Clone)]
pub struct DateIntervalToArrayTransformer {
    fields: Vec<String>,
    pad: bool,
}

impl DateIntervalToArrayTransformer {
    /// `new DateIntervalToArrayTransformer($fields, $pad)`.
    #[must_use]
    pub fn new(fields: Option<Vec<String>>, pad: bool) -> Self {
        let fields = fields.unwrap_or_else(|| {
            [
                "years", "months", "days", "hours", "minutes", "seconds", "invert",
            ]
            .map(str::to_owned)
            .to_vec()
        });
        Self { fields, pad }
    }

    /// `array_intersect_key($array, array_flip($this->fields))`.
    fn intersect_fields(&self, array: &PhpArray) -> PhpArray {
        let keys: Vec<Key> = self.fields.iter().map(|f| Key::from(f.as_str())).collect();
        array
            .iter()
            .filter(|(key, _)| keys.contains(key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    }

    /// `isset($value[$field])`.
    fn isset(value: &PhpArray, field: &str) -> bool {
        value
            .get(&Key::from(field))
            .is_some_and(|v| !matches!(v, Value::Null))
    }

    /// `empty($value[$field]) ? '0' : $value[$field]`, as `%s` writes it.
    fn part(value: &PhpArray, field: &str) -> Result<PhpString, Error> {
        match value.get(&Key::from(field)) {
            Some(part) if part.is_truthy() => php::string_cast(part),
            _ => Ok(PhpString::from("0")),
        }
    }
}

impl DataTransformerInterface for DateIntervalToArrayTransformer {
    fn transform(&self, date_interval: &Value) -> Result<Value, Error> {
        if matches!(date_interval, Value::Null) {
            let mut empty = PhpArray::new();
            for field in [
                "years", "months", "weeks", "days", "hours", "minutes", "seconds",
            ] {
                empty.insert(field, Value::from(""));
            }
            empty.insert("invert", Value::Bool(false));
            return Ok(Value::Array(self.intersect_fields(&empty)));
        }
        let Some(date_interval) = php::date_interval_of(date_interval) else {
            return Err(Error::unexpected_type(date_interval, "DateInterval"));
        };
        let mut result = PhpArray::new();
        for (field, char) in AVAILABLE_FIELDS {
            let char = if self.pad {
                char.to_ascii_uppercase()
            } else {
                char
            };
            result.insert(
                field,
                Value::from(date_interval.format(&format!("%{char}"))),
            );
        }
        if self.fields.iter().any(|f| f == "weeks") {
            result.insert("weeks", Value::from("0"));
            let days = result
                .get(&Key::from(DAYS))
                .map(php::string_cast)
                .transpose()?
                .map(|days| days.to_string_lossy().parse::<i64>().unwrap_or(0));
            if let Some(days) = days
                && days >= 7
            {
                result.insert("weeks", Value::from((days / 7).to_string()));
                result.insert(DAYS, Value::from((days % 7).to_string()));
            }
        }
        let invert = result
            .get(&Key::from(INVERT))
            .is_some_and(|v| v.to_php_string().is_some_and(|s| s.as_bytes() == b"-"));
        result.insert(INVERT, Value::Bool(invert));

        Ok(Value::Array(self.intersect_fields(&result)))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let value = match value {
            Value::Null => return Ok(Value::Null),
            Value::Array(value) => value,
            _ => return Err(Error::unexpected_type(value, "array")),
        };
        let mut imploded = Vec::new();
        for part in value.values() {
            imploded.extend_from_slice(php::string_cast(part)?.as_bytes());
        }
        if imploded.is_empty() {
            return Ok(Value::Null);
        }
        let empty_fields: Vec<&str> = self
            .fields
            .iter()
            .filter(|field| !Self::isset(value, field))
            .map(String::as_str)
            .collect();
        if !empty_fields.is_empty() {
            return Err(Error::transformation_failed(format!(
                "The fields \"{}\" should not be empty.",
                empty_fields.join("\", \"")
            )));
        }
        if Self::isset(value, INVERT)
            && !matches!(value.get(&Key::from(INVERT)), Some(Value::Bool(_)))
        {
            return Err(Error::transformation_failed(
                "The value of \"invert\" must be boolean.",
            ));
        }
        for (field, _) in AVAILABLE_FIELDS {
            if field != INVERT
                && let Some(part) = value.get(&Key::from(field))
                && !matches!(part, Value::Null)
            {
                let part = php::string_cast(part)?;
                if part.is_empty() || !part.as_bytes().iter().all(u8::is_ascii_digit) {
                    return Err(Error::transformation_failed(format!(
                        "This amount of \"{field}\" is invalid."
                    )));
                }
            }
        }
        let weeks = value.get(&Key::from("weeks"));
        let (day_part, day_letter) = match weeks {
            Some(weeks) if weeks.is_truthy() => (php::string_cast(weeks)?, 'W'),
            _ => (Self::part(value, DAYS)?, 'D'),
        };
        let mut interval = Vec::new();
        interval.push(b'P');
        interval.extend_from_slice(Self::part(value, YEARS)?.as_bytes());
        interval.push(b'Y');
        interval.extend_from_slice(Self::part(value, MONTHS)?.as_bytes());
        interval.push(b'M');
        interval.extend_from_slice(day_part.as_bytes());
        interval.push(u8::try_from(day_letter).unwrap_or(b'D'));
        interval.push(b'T');
        interval.extend_from_slice(Self::part(value, HOURS)?.as_bytes());
        interval.push(b'H');
        interval.extend_from_slice(Self::part(value, MINUTES)?.as_bytes());
        interval.push(b'M');
        interval.extend_from_slice(Self::part(value, SECONDS)?.as_bytes());
        interval.push(b'S');
        let mut date_interval = php::new_date_interval(&interval)
            .map_err(|e| Error::transformation_failed(e.message.clone()).with_previous(e))?;
        if let Some(invert) = value.get(&Key::from(INVERT))
            && !matches!(invert, Value::Null)
        {
            date_interval.invert = invert.is_truthy();
        }

        Ok(Value::new_object(date_interval))
    }
}
