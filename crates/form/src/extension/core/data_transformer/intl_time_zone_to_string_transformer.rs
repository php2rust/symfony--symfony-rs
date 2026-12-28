//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\IntlTimeZoneToStringTransformer.php.
//!
//! The zones are php-intl's `IntlTimeZone`s ([`crate::intl_time_zone`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/IntlTimeZoneToStringTransformer.php

use php2rs_compatibility_tools::intl::{IntlTimeZone, UNKNOWN_ZONE_ID};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::intl_time_zone::{intl_time_zone_of, intl_time_zone_value};

/// `IntlTimeZoneToStringTransformer`: an `\IntlTimeZone` (or an array of
/// them) and its ID.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct IntlTimeZoneToStringTransformer {
    multiple: bool,
}

impl IntlTimeZoneToStringTransformer {
    /// `new IntlTimeZoneToStringTransformer($multiple)`.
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

impl DataTransformerInterface for IntlTimeZoneToStringTransformer {
    fn transform(&self, intl_time_zone: &Value) -> Result<Value, Error> {
        if matches!(intl_time_zone, Value::Null) {
            return Ok(Value::Null);
        }

        if self.multiple {
            let Value::Array(zones) = intl_time_zone else {
                return Err(Error::transformation_failed(
                    "Expected an array of \\IntlTimeZone objects.",
                ));
            };

            return array_map(zones, |zone| Self::default().transform(zone));
        }

        let Some(zone) = intl_time_zone_of(intl_time_zone) else {
            return Err(Error::transformation_failed(
                "Expected a \\IntlTimeZone object.",
            ));
        };

        Ok(Value::from(zone.get_id()))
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

        let Value::String(id) = value else {
            return Err(Error::transformation_failed(
                "Expected a timezone identifier string.",
            ));
        };
        let id = id.to_string_lossy();

        let intl_time_zone = IntlTimeZone::create_time_zone(&id).map_err(|e| {
            Error::php(php2rs_compatibility_tools::value::Thrown::new(
                "Unsupported",
                e.to_string(),
                0,
            ))
        })?;

        if intl_time_zone.get_id() == UNKNOWN_ZONE_ID {
            return Err(Error::transformation_failed(format!(
                "Unknown timezone identifier \"{id}\"."
            )));
        }

        Ok(intl_time_zone_value(intl_time_zone))
    }
}
