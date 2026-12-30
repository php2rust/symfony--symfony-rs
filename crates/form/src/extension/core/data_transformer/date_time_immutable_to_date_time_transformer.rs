//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateTimeImmutableToDateTimeTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateTimeImmutableToDateTimeTransformer.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::{DateTime, date_of};
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::object::is_instance;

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

        let Some(date) = date_of_class(value, "DateTimeImmutable") else {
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

        let Some(date) = date_of_class(value, "DateTime") else {
            return Err(Error::transformation_failed("Expected a \\DateTime."));
        };

        // `\DateTimeImmutable::createFromMutable($value)`
        Ok(Value::new_object(date))
    }
}

/// `$value instanceof $class`: the date of the value. It can also be a date
/// that Doctrine DBAL read from a database, which has another Rust type.
fn date_of_class(value: &Value, class: &str) -> Option<DateTimeImmutable> {
    let object = value.as_object()?;
    is_instance(&**object, class)
        .then(|| date_of(value))
        .flatten()
}
