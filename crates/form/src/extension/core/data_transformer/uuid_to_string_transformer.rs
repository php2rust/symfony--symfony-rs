//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\UuidToStringTransformer.php.
//!
//! The uuids are symfony-uid's `UidValue` objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/UuidToStringTransformer.php

use php2rs_compatibility_tools::value::{Thrown, Value};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Uuid, uuid};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `UuidToStringTransformer`: a `Uuid` and its RFC 9562 string.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UuidToStringTransformer;

impl DataTransformerInterface for UuidToStringTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        if matches!(value, Value::Null) {
            return Ok(Value::Null);
        }

        let Some(Uid::Uuid(uuid)) = UidValue::of(value) else {
            return Err(Error::transformation_failed("Expected a Uuid."));
        };

        Ok(Value::from(symfony_uid::AbstractUid::to_string(&uuid)))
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

        let invalid = || {
            format!(
                "The value \"{}\" is not a valid UUID.",
                text.to_string_lossy()
            )
        };
        if !Uuid::is_valid(text.as_bytes(), uuid::FORMAT_RFC_9562) {
            return Err(Error::transformation_failed(invalid()));
        }

        match Uuid::from_string(text.as_bytes()) {
            Ok(uuid) => Ok(UidValue::value(Uid::Uuid(uuid))),
            Err(e) => Err(Error::transformation_failed(invalid())
                .with_previous(Error::php(Thrown::new(e.class().name(), e.message(), 0)))),
        }
    }
}
