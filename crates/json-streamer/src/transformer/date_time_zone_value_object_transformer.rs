//! Port of symfony/json-streamer Transformer/DateTimeZoneValueObjectTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Transformer/DateTimeZoneValueObjectTransformer.php

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::date::object::zone_of;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::Type;

use super::ValueObjectTransformerInterface;
use crate::exception::Previous;
use crate::{Error, Result};

/// `DateTimeZoneValueObjectTransformer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DateTimeZoneValueObjectTransformer;

impl ValueObjectTransformerInterface for DateTimeZoneValueObjectTransformer {
    fn transform(&self, object: &Value, _options: &PhpArray) -> Result<Value> {
        let Some(zone) = zone_of(object) else {
            return Err(Error::invalid_argument(
                "The native value must be an instance of \"\\DateTimeZone\".",
            ));
        };
        Ok(Value::from(zone.get_name()))
    }

    fn reverse_transform(&self, scalar: &Value, _options: &PhpArray) -> Result<Value> {
        let Value::String(name) = scalar else {
            return Err(Error::invalid_argument(format!(
                "The JSON value must be a string, \"{}\" given.",
                scalar.debug_type()
            )));
        };
        match DateTimeZone::new(&name.to_string_lossy()) {
            Ok(zone) => Ok(Value::new_object(zone)),
            Err(error) => Err(Error::invalid_argument(error.message()).with_previous(
                Previous::Thrown(php2rs_compatibility_tools::date::object::thrown(&error)),
            )),
        }
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }

    fn value_object_class_name(&self) -> &'static str {
        "DateTimeZone"
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeZoneValueObjectTransformer"
    }
}
