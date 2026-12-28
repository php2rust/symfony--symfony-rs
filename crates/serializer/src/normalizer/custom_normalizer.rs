//! Port of Symfony\Component\Serializer\Normalizer\CustomNormalizer.php:
//! an object that normalizes and denormalizes itself
//! (`NormalizableInterface::normalize()`,
//! `DenormalizableInterface::denormalize()`), called through its PHP
//! methods with the serializer as a [`ComponentObject`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/CustomNormalizer.php Normalizer/DenormalizableInterface.php Normalizer/NormalizableInterface.php

use php2rs_compatibility_tools::value::{Object, Thrown, Value};

use super::{
    DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
    extract_object_to_populate,
};
use crate::component_object::ComponentObject;
use crate::exception::Error;
use crate::{Context, Link, LinkSlot, Result, SerializerAwareInterface, SerializerComponent, php};

/// `NormalizableInterface::class`.
pub const NORMALIZABLE_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\NormalizableInterface";
/// `DenormalizableInterface::class`.
pub const DENORMALIZABLE_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizableInterface";

/// `CustomNormalizer`.
#[derive(Debug, Default)]
pub struct CustomNormalizer {
    serializer: LinkSlot,
}

impl CustomNormalizer {
    /// `new CustomNormalizer()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `$this->serializer` as a PHP value (`null` when none is set).
    fn serializer_value(&self) -> Value {
        self.serializer
            .get()
            .map_or(Value::Null, ComponentObject::value)
    }
}

/// `$object->$method(...$arguments)`.
fn call(object: &Object, method: &str, arguments: &[Value]) -> std::result::Result<Value, Thrown> {
    object.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
            0,
        ))
    })
}

fn format_value(format: Option<&str>) -> Value {
    format.map_or(Value::Null, Value::from)
}

impl SupportedTypesInterface for CustomNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![
            (NORMALIZABLE_INTERFACE.to_owned(), Some(true)),
            (DENORMALIZABLE_INTERFACE.to_owned(), Some(true)),
        ]
    }
}

impl NormalizerInterface for CustomNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        let Some(object) = data.as_object() else {
            return Err(Error::php(Thrown::new(
                "Error",
                format!(
                    "Call to a member function normalize() on {}",
                    data.debug_type()
                ),
                0,
            )));
        };
        call(
            object,
            "normalize",
            &[
                self.serializer_value(),
                format_value(format),
                Value::Array(context.clone()),
            ],
        )
        .map_err(Error::php)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::value_instance_of(data, NORMALIZABLE_INTERFACE))
    }
}

impl DenormalizerInterface for CustomNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let object = match extract_object_to_populate(ty, context, None) {
            Some(object) => object,
            None => php::new_instance(ty).map_err(Error::php)?,
        };
        call(
            &object,
            "denormalize",
            &[
                self.serializer_value(),
                data,
                format_value(format),
                Value::Array(context.clone()),
            ],
        )
        .map_err(Error::php)?;
        Ok(Value::Object(object))
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::is_subclass_of(ty, DENORMALIZABLE_INTERFACE))
    }
}

impl SerializerAwareInterface for CustomNormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.serializer.set(serializer);
    }
}

impl SerializerComponent for CustomNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\CustomNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }
}
