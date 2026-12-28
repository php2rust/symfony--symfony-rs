//! Port of Symfony\Component\Serializer\Normalizer\UnwrappingDenormalizer.php:
//! denormalizes the part of the data at `unwrap_path`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/UnwrappingDenormalizer.php

use php2rs_compatibility_tools::value::Value;
use symfony_property_access::{PathArg, PropertyAccessorInterface};

use super::object_normalizer::{SharedPropertyAccessor, default_property_accessor};
use super::{DenormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::{Context, Link, LinkSlot, Result, SerializerAwareInterface, SerializerComponent, php};

/// `UnwrappingDenormalizer::UNWRAP_PATH`.
pub const UNWRAP_PATH: &str = "unwrap_path";

/// The context key that marks data as unwrapped.
const UNWRAPPED: &str = "unwrapped";

/// `UnwrappingDenormalizer`.
pub struct UnwrappingDenormalizer {
    property_accessor: SharedPropertyAccessor,
    serializer: LinkSlot,
}

impl std::fmt::Debug for UnwrappingDenormalizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnwrappingDenormalizer")
            .finish_non_exhaustive()
    }
}

impl UnwrappingDenormalizer {
    /// `new UnwrappingDenormalizer($propertyAccessor)`: without one,
    /// `PropertyAccess::createPropertyAccessor()`.
    pub fn new(property_accessor: Option<SharedPropertyAccessor>) -> Self {
        Self {
            property_accessor: property_accessor.unwrap_or_else(default_property_accessor),
            serializer: LinkSlot::new(),
        }
    }
}

impl Default for UnwrappingDenormalizer {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SupportedTypesInterface for UnwrappingDenormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![("*".to_owned(), Some(false))]
    }
}

impl DenormalizerInterface for UnwrappingDenormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let property_path = php::ArrayExt::get_str(context, UNWRAP_PATH)
            .cloned()
            .unwrap_or(Value::Null);
        let mut context = context.clone();
        context.insert(UNWRAPPED, Value::Bool(true));

        let mut data = data;
        if property_path.is_truthy() {
            let path = php2rs_compatibility_tools::value::ops::to_string(&property_path)
                .map_err(Error::php)?;
            let path = path.to_string_lossy();
            if !self
                .property_accessor
                .is_readable(&data, PathArg::String(&path))?
            {
                return Ok(Value::Null);
            }
            data = self
                .property_accessor
                .get_value(&data, PathArg::String(&path))?;
        }

        let serializer = self.serializer.get();
        let Some(denormalizer) = serializer.as_ref().and_then(|s| s.as_denormalizer()) else {
            return Err(Error::logic(
                "Cannot unwrap path because the injected serializer is not a denormalizer.",
            ));
        };
        denormalizer.denormalize(data, ty, format, &context)
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        _ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        Ok(php::ArrayExt::get_str(context, UNWRAP_PATH).is_some()
            && php::non_null(context, UNWRAPPED).is_none())
    }
}

impl SerializerAwareInterface for UnwrappingDenormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.serializer.set(serializer);
    }
}

impl SerializerComponent for UnwrappingDenormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\UnwrappingDenormalizer".to_owned()
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }
}
