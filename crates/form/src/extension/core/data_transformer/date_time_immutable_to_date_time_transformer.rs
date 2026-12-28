//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateTimeImmutableToDateTimeTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateTimeImmutableToDateTimeTransformer.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::Value;

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `DateTimeImmutableToDateTimeTransformer`: a `\DateTimeImmutable` and a
/// `\DateTime` of the same instant and zone.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DateTimeImmutableToDateTimeTransformer;

impl DataTransformerInterface for DateTimeImmutableToDateTimeTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        if value.is_null() {
            return Ok(Value::Null);
        }

        let Some(date) = object(value).and_then(|o| o.downcast_ref::<DateTimeImmutable>().cloned())
        else {
            return Err(Error::transformation_failed(
                "Expected a \\DateTimeImmutable.",
            ));
        };

        // `\DateTime::createFromImmutable($value)`
        Ok(DateTime::object(date))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        if value.is_null() {
            return Ok(Value::Null);
        }

        let Some(date) =
            object(value).and_then(|o| o.downcast_ref::<DateTime>().map(DateTime::get))
        else {
            return Err(Error::transformation_failed("Expected a \\DateTime."));
        };

        // `\DateTimeImmutable::createFromMutable($value)`
        Ok(Value::new_object(date))
    }
}

/// The object a value holds.
fn object(value: &Value) -> Option<&dyn php2rs_compatibility_tools::value::PhpObject> {
    match value {
        Value::Object(object) => Some(&**object),
        _ => None,
    }
}
