//! Port of
//! Symfony\Component\Serializer\Normalizer\JsonSerializableNormalizer.php:
//! a `\JsonSerializable` object through what its `jsonSerialize()`
//! returns.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/JsonSerializableNormalizer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::abstract_normalizer::AbstractNormalizer;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::mapping::factory::ClassMetadataFactoryInterface;
use crate::name_converter::NameConverterInterface;
use crate::{Context, Link, Result, SerializerAwareInterface, SerializerComponent, php};

/// `\JsonSerializable::class`.
const JSON_SERIALIZABLE: &str = "JsonSerializable";

/// `JsonSerializableNormalizer`.
#[derive(Debug)]
pub struct JsonSerializableNormalizer {
    base: AbstractNormalizer,
}

impl JsonSerializableNormalizer {
    /// `new JsonSerializableNormalizer($classMetadataFactory,
    /// $nameConverter, $defaultContext)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for callbacks in `default_context` that
    /// are not callable.
    pub fn new(
        class_metadata_factory: Option<Arc<dyn ClassMetadataFactoryInterface>>,
        name_converter: Option<Arc<dyn NameConverterInterface>>,
        default_context: &PhpArray,
    ) -> Result<Self> {
        Ok(Self {
            base: AbstractNormalizer::new(class_metadata_factory, name_converter, default_context)?,
        })
    }
}

/// `$data->jsonSerialize()`.
fn json_serialize(
    object: &php2rs_compatibility_tools::value::Object,
) -> std::result::Result<Value, Thrown> {
    object
        .json_serialize()
        .or_else(|| object.call_method("jsonSerialize", &[]))
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::jsonSerialize()",
                    object.class()
                ),
                0,
            ))
        })
}

impl SupportedTypesInterface for JsonSerializableNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(JSON_SERIALIZABLE.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for JsonSerializableNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        let mut context = context.clone();
        if let Some(object) = data.as_object()
            && self.base.is_circular_reference(object, &mut context)
        {
            return self
                .base
                .handle_circular_reference(object, format, &context);
        }

        let Some(object) = data
            .as_object()
            .filter(|object| php::instance_of(object, JSON_SERIALIZABLE))
        else {
            return Err(Error::invalid_argument(format!(
                "The object must implement \"{JSON_SERIALIZABLE}\"."
            )));
        };

        let serializer = self.base.serializer.get();
        let Some(normalizer) = serializer.as_ref().and_then(|s| s.as_normalizer()) else {
            return Err(Error::logic(
                "Cannot normalize object because injected serializer is not a normalizer.",
            ));
        };

        let json_data = json_serialize(object).map_err(Error::php)?;
        normalizer.normalize(&json_data, format, &context)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::value_instance_of(data, JSON_SERIALIZABLE))
    }
}

impl DenormalizerInterface for JsonSerializableNormalizer {
    fn denormalize(
        &self,
        _data: Value,
        _ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<Value> {
        Err(Error::logic(format!(
            "Cannot denormalize with \"{JSON_SERIALIZABLE}\"."
        )))
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        _ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(false)
    }
}

impl SerializerAwareInterface for JsonSerializableNormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.base.serializer.set(serializer);
    }
}

impl SerializerComponent for JsonSerializableNormalizer {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.base.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\JsonSerializableNormalizer".to_owned()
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
