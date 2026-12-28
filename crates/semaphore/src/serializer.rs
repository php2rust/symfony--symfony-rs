//! `SemaphoreKeyNormalizer`: a `Key` through its `__serialize()` array,
//! for symfony/serializer (feature `serializer`).
//!
//! Upstream: symfony/semaphore Serializer/SemaphoreKeyNormalizer.php

use php2rs_compatibility_tools::value::{Key as ArrayKey, PhpArray, Value};
use symfony_serializer::exception::Error;
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Context, Result, SerializerComponent};

use crate::exception::ExceptionClass;
use crate::key::{self, Key};

/// `SemaphoreKeyNormalizer::class`.
pub const CLASS: &str = "Symfony\\Component\\Semaphore\\Serializer\\SemaphoreKeyNormalizer";

/// `SemaphoreKeyNormalizer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SemaphoreKeyNormalizer;

impl SemaphoreKeyNormalizer {
    /// `new SemaphoreKeyNormalizer()`.
    pub fn new() -> Self {
        Self
    }
}

impl SupportedTypesInterface for SemaphoreKeyNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(key::CLASS.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for SemaphoreKeyNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        let key = Key::from_value(data).ok_or_else(|| {
            Error::invalid_argument(format!("The object must be a \"{}\".", key::CLASS))
        })?;
        key.serialize_data()
            .map(Value::Array)
            .map_err(|e| Error::php(e.to_thrown()))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(Key::from_value(data).is_some())
    }
}

/// `isset($data[$field])`: present and not null.
fn isset<'a>(data: &'a PhpArray, field: &str) -> Option<&'a Value> {
    data.get(&ArrayKey::from(field))
        .filter(|value| !matches!(value, Value::Null))
}

impl DenormalizerInterface for SemaphoreKeyNormalizer {
    fn denormalize(
        &self,
        data: Value,
        _ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<Value> {
        let class = key::CLASS;
        let Value::Array(data) = data else {
            return Err(Error::for_unexpected_data_type(
                format!("Expected an array to denormalize \"{class}\"."),
                &data,
                &["array"],
                None,
                false,
            ));
        };
        for (field, expected_type) in [("resource", "string"), ("limit", "int"), ("weight", "int")]
        {
            let Some(value) = data.get(&ArrayKey::from(field)) else {
                return Err(Error::for_unexpected_data_type(
                    format!("Missing required field \"{field}\" to denormalize \"{class}\"."),
                    &Value::Array(data),
                    &[expected_type],
                    None,
                    false,
                ));
            };
            let valid = if expected_type == "string" {
                matches!(value, Value::String(_))
            } else {
                matches!(value, Value::Int(_))
            };
            if !valid {
                return Err(Error::for_unexpected_data_type(
                    format!(
                        "Field \"{field}\" must be of type \"{expected_type}\" to denormalize \"{class}\"."
                    ),
                    value,
                    &[expected_type],
                    None,
                    false,
                ));
            }
        }
        if let Some(value) = isset(&data, "expiringTime")
            && !matches!(value, Value::Int(_) | Value::Float(_))
        {
            return Err(Error::for_unexpected_data_type(
                format!(
                    "Field \"expiringTime\" must be of type \"float\" or null to denormalize \"{class}\"."
                ),
                value,
                &["float", "null"],
                None,
                false,
            ));
        }
        if let Some(value) = isset(&data, "state")
            && !matches!(value, Value::Array(_))
        {
            return Err(Error::for_unexpected_data_type(
                format!("Field \"state\" must be of type \"array\" to denormalize \"{class}\"."),
                value,
                &["array"],
                None,
                false,
            ));
        }
        match Key::unserialize_data(&data) {
            Ok(key) => Ok(key.to_value()),
            Err(e) if e.class() == &ExceptionClass::InvalidArgument => {
                Err(Error::not_normalizable(e.message()).with_previous(Error::php(e.to_thrown())))
            }
            Err(e) if e.is_a("TypeError") => Err(Error::not_normalizable(format!(
                "Failed to denormalize \"{class}\": {}",
                e.message()
            ))
            .with_previous(Error::php(e.to_thrown()))),
            Err(e) => Err(Error::php(e.to_thrown())),
        }
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(ty == key::CLASS)
    }
}

impl SerializerComponent for SemaphoreKeyNormalizer {
    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
