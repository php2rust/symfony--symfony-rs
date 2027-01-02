//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\WeekToArrayTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/WeekToArrayTransformer.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::base_date_time_transformer::transformation_failed;
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php::implode_keys;

/// `WeekToArrayTransformer`: a week as `Y-\WW` text and as an array of
/// `year` and `week`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WeekToArrayTransformer;

/// `'/^(?P<year>\d{4,})-W(?P<week>\d{2})$/'`: the year and the week.
fn parse(value: &[u8]) -> Option<(i64, i64)> {
    let digits = |bytes: &[u8]| {
        bytes.iter().all(u8::is_ascii_digit).then(|| {
            bytes.iter().fold(0i64, |n, b| {
                n.saturating_mul(10).saturating_add(i64::from(b - b'0'))
            })
        })
    };
    // `$` also matches before a final newline.
    let value = value.strip_suffix(b"\n").unwrap_or(value);
    match value {
        [y @ .., b'-', b'W', w0, w1] if y.len() >= 4 => Some((digits(y)?, digits(&[*w0, *w1])?)),
        _ => None,
    }
}

impl DataTransformerInterface for WeekToArrayTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        if value.is_null() || value.identical(&Value::from("")) {
            let mut result = PhpArray::new();
            result.insert(Key::from("year"), Value::Null);
            result.insert(Key::from("week"), Value::Null);
            return Ok(Value::from(result));
        }

        let Value::String(string) = value else {
            return Err(Error::transformation_failed(format!(
                "Value is expected to be a string but was \"{}\".",
                value.debug_type()
            )));
        };

        let Some((year, week)) = parse(string.as_bytes()) else {
            return Err(Error::transformation_failed(
                "Given data does not follow the date format \"Y-\\WW\".",
            ));
        };

        let mut result = PhpArray::new();
        result.insert(Key::from("year"), Value::from(year));
        result.insert(Key::from("week"), Value::from(week));
        Ok(Value::from(result))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let array = match value {
            Value::Null => return Ok(Value::Null),
            Value::Array(array) if array.is_empty() => return Ok(Value::Null),
            Value::Array(array) => array,
            _ => {
                return Err(Error::transformation_failed(format!(
                    "Value is expected to be an array, but was \"{}\".",
                    value.debug_type()
                )));
            }
        };

        let Some(year) = array.get(&Key::from("year")) else {
            return Err(Error::transformation_failed("Key \"year\" is missing."));
        };
        let Some(week) = array.get(&Key::from("week")) else {
            return Err(Error::transformation_failed("Key \"week\" is missing."));
        };

        let additional_keys: Vec<Key> = array
            .keys()
            .filter(|key| **key != Key::from("year") && **key != Key::from("week"))
            .cloned()
            .collect();
        if !additional_keys.is_empty() {
            return Err(Error::transformation_failed(format!(
                "Expected only keys \"year\" and \"week\" to be present, but also got [\"{}\"].",
                implode_keys(&additional_keys)
            )));
        }

        if year.is_null() && week.is_null() {
            return Ok(Value::Null);
        }

        let Value::Int(year) = *year else {
            return Err(Error::transformation_failed(format!(
                "Year is expected to be an integer, but was \"{}\".",
                year.debug_type()
            )));
        };
        let Value::Int(week) = *week else {
            return Err(Error::transformation_failed(format!(
                "Week is expected to be an integer, but was \"{}\".",
                week.debug_type()
            )));
        };

        if year < 1 {
            return Err(Error::transformation_failed(format!(
                "Year \"{year}\" is not a valid year."
            )));
        }

        // The 28th December is always in the last week of the year
        let last_week = DateTimeImmutable::new("@0", None)
            .and_then(|date| date.set_date(year, 12, 28))
            .map_err(|e| transformation_failed(&e))?
            .format("W")
            .parse::<i64>()
            .unwrap_or(0);
        if week < 1 || week > last_week {
            return Err(Error::transformation_failed(format!(
                "Week \"{week}\" does not exist for year \"{year}\"."
            )));
        }

        Ok(Value::from(format!("{year:04}-W{week:02}")))
    }
}
