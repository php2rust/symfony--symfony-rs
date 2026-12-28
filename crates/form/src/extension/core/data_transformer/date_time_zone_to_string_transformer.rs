//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateTimeZoneToStringTransformer.php.
//!
//! The zones are php-date's `DateTimeZone` objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateTimeZoneToStringTransformer.php

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::date::object::{thrown, zone_of};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `DateTimeZoneToStringTransformer`: a `\DateTimeZone` (or an array of
/// them) and its name.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DateTimeZoneToStringTransformer {
    multiple: bool,
}

impl DateTimeZoneToStringTransformer {
    /// `new DateTimeZoneToStringTransformer($multiple)`.
    pub const fn new(multiple: bool) -> Self {
        Self { multiple }
    }
}

/// `array_map($f, $array)`.
fn array_map(array: &PhpArray, f: impl Fn(&Value) -> Result<Value, Error>) -> Result<Value, Error> {
    let mut mapped = PhpArray::new();
    for (key, value) in array.iter() {
        mapped.insert(key.clone(), f(value)?);
    }
    Ok(Value::from(mapped))
}

impl DataTransformerInterface for DateTimeZoneToStringTransformer {
    fn transform(&self, date_time_zone: &Value) -> Result<Value, Error> {
        if matches!(date_time_zone, Value::Null) {
            return Ok(Value::Null);
        }

        if self.multiple {
            let Value::Array(zones) = date_time_zone else {
                return Err(Error::transformation_failed(
                    "Expected an array of \\DateTimeZone objects.",
                ));
            };

            return array_map(zones, |zone| Self::default().transform(zone));
        }

        let Some(zone) = zone_of(date_time_zone) else {
            return Err(Error::transformation_failed(
                "Expected a \\DateTimeZone object.",
            ));
        };

        Ok(Value::from(zone.get_name()))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        if matches!(value, Value::Null) {
            return Ok(Value::Null);
        }

        if self.multiple {
            let Value::Array(values) = value else {
                return Err(Error::transformation_failed(
                    "Expected an array of timezone identifier strings.",
                ));
            };

            return array_map(values, |value| Self::default().reverse_transform(value));
        }

        let Value::String(name) = value else {
            return Err(Error::transformation_failed(
                "Expected a timezone identifier string.",
            ));
        };

        match DateTimeZone::new(&name.to_string_lossy()) {
            Ok(zone) => Ok(Value::new_object(zone)),
            Err(e) => {
                let previous = thrown(&e);
                let message = previous.message.to_string_lossy().into_owned();
                Err(Error::transformation_failed(message).with_previous(Error::php(previous)))
            }
        }
    }
}
