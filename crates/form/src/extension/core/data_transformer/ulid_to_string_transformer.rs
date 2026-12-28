//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\UlidToStringTransformer.php.
//!
//! The ulids are symfony-uid's `UidValue` objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/UlidToStringTransformer.php

use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_uid::Ulid;
use symfony_uid::value::{Uid, UidValue};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `UlidToStringTransformer`: a `Ulid` and its base 32 string.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UlidToStringTransformer;

impl DataTransformerInterface for UlidToStringTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        if matches!(value, Value::Null) {
            return Ok(Value::Null);
        }

        let Some(Uid::Ulid(ulid)) = UidValue::of(value) else {
            return Err(Error::transformation_failed("Expected a Ulid."));
        };

        Ok(Value::from(symfony_uid::AbstractUid::to_string(&ulid)))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let Value::String(text) = value else {
            if matches!(value, Value::Null) {
                return Ok(Value::Null);
            }
            return Err(Error::transformation_failed("Expected a string."));
        };
        if text.as_bytes().is_empty() {
            return Ok(Value::Null);
        }

        match Ulid::new(Some(text.as_bytes())) {
            Ok(ulid) => Ok(UidValue::value(Uid::Ulid(ulid))),
            Err(e) => Err(Error::transformation_failed(format!(
                "The value \"{}\" is not a valid ULID.",
                text.to_string_lossy()
            ))
            .with_previous(Error::php(Thrown::new(e.class().name(), e.message(), 0)))),
        }
    }
}
