//! `LockKeyNormalizer`: a `Key` through its `__serialize()` array, for
//! symfony/serializer (feature `serializer`).
//!
//! Upstream: symfony/lock Serializer/LockKeyNormalizer.php

use php2rs_compatibility_tools::value::{Key as ArrayKey, PhpArray, Value};
use symfony_serializer::exception::Error;
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Context, Result, SerializerComponent};

use crate::key::{self, Key};

/// `LockKeyNormalizer::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Serializer\\LockKeyNormalizer";

/// `LockKeyNormalizer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct LockKeyNormalizer;

impl LockKeyNormalizer {
    /// `new LockKeyNormalizer()`.
    pub fn new() -> Self {
        Self
    }
}

impl SupportedTypesInterface for LockKeyNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(key::CLASS.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for LockKeyNormalizer {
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

impl DenormalizerInterface for LockKeyNormalizer {
    fn denormalize(
        &self,
        data: Value,
        _ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<Value> {
        let Value::Array(mut data) = data else {
            return Err(Error::unexpected_value(format!(
                "The data to denormalize into \"{}\" must be an array, \"{}\" given.",
                key::CLASS,
                data.debug_type()
            )));
        };
        // The XML encoder decodes null and empty arrays as empty strings.
        if is_empty_string(data.get(&ArrayKey::from("expiringTime"))) {
            data.insert("expiringTime", Value::Null);
        }
        if is_empty_string(data.get(&ArrayKey::from("state"))) {
            data.insert("state", Value::Array(PhpArray::new()));
        }
        Key::unserialize_data(&data)
            .map(|key| key.to_value())
            .map_err(|e| Error::php(e.to_thrown()))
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

fn is_empty_string(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::String(text)) if text.is_empty())
}

impl SerializerComponent for LockKeyNormalizer {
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
