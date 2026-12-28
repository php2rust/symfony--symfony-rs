//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DatePointToDateTimeTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DatePointToDateTimeTransformer.php

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::Value;
use symfony_clock::DatePoint;
use symfony_clock::object::DATE_POINT_CLASS;

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `DatePointToDateTimeTransformer`: a `DatePoint` and a `\DateTime` of
/// the same instant and zone.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DatePointToDateTimeTransformer;

impl DataTransformerInterface for DatePointToDateTimeTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        if value.is_null() {
            return Ok(Value::Null);
        }

        let Some(point) = value
            .as_object()
            .and_then(|o| o.downcast_ref::<DatePoint>())
        else {
            return Err(Error::transformation_failed(format!(
                "Expected a \"{DATE_POINT_CLASS}\"."
            )));
        };

        // `\DateTime::createFromImmutable($value)`
        Ok(DateTime::object((**point).clone()))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        if value.is_null() {
            return Ok(Value::Null);
        }

        let Some(date) = value
            .as_object()
            .and_then(|o| o.downcast_ref::<DateTime>().map(DateTime::get))
        else {
            return Err(Error::transformation_failed("Expected a \\DateTime."));
        };

        // `DatePoint::createFromMutable($value)`
        Ok(Value::new_object(DatePoint::create_from_interface(&date)))
    }
}
