//! Port of Symfony\Component\Serializer\Internal\WeakSerializer.php:
//! forwards every call to a serializer, without keeping it alive.
//!
//! `getSupportedTypes()`, `supportsEncoding()` and `supportsDecoding()`
//! cannot fail here: once the serializer is released they give no type and
//! `false`, where PHP throws.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Internal/WeakSerializer.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::{PhpString, Value};

use super::Serializer;
use crate::encoder::{DecoderInterface, EncoderInterface};
use crate::exception::Error;
use crate::normalizer::{
    DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use crate::{Context, Result, SerializerComponent, SerializerInterface};

/// `WeakSerializer`.
#[derive(Debug)]
pub(super) struct WeakSerializer(pub(super) Weak<Serializer>);

impl WeakSerializer {
    /// `getSerializer()`.
    fn get_serializer(&self) -> Result<Arc<Serializer>> {
        self.0
            .upgrade()
            .ok_or_else(|| Error::logic("The serializer was released when the kernel shut down."))
    }
}

impl SerializerInterface for WeakSerializer {
    fn serialize(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        self.get_serializer()?.serialize(data, format, context)
    }

    fn deserialize(
        &self,
        data: &Value,
        ty: &str,
        format: &str,
        context: &Context,
    ) -> Result<Value> {
        self.get_serializer()?
            .deserialize(data, ty, format, context)
    }
}

impl SupportedTypesInterface for WeakSerializer {
    fn get_supported_types(&self, format: Option<&str>) -> SupportedTypes {
        self.0
            .upgrade()
            .map_or_default(|serializer| serializer.get_supported_types(format))
    }
}

impl NormalizerInterface for WeakSerializer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        self.get_serializer()?.normalize(data, format, context)
    }

    fn supports_normalization(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        self.get_serializer()?
            .supports_normalization(data, format, context)
    }
}

impl DenormalizerInterface for WeakSerializer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        self.get_serializer()?
            .denormalize(data, ty, format, context)
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        self.get_serializer()?
            .supports_denormalization(data, ty, format, context)
    }
}

impl EncoderInterface for WeakSerializer {
    fn encode(&self, data: &Value, format: &str, context: &Context) -> Result<PhpString> {
        self.get_serializer()?.encode(data, format, context)
    }

    fn supports_encoding(&self, format: &str, context: &Context) -> bool {
        self.0
            .upgrade()
            .is_some_and(|serializer| serializer.supports_encoding(format, context))
    }

    fn is_context_aware(&self) -> bool {
        true
    }
}

impl DecoderInterface for WeakSerializer {
    fn decode(&self, data: &[u8], format: &str, context: &Context) -> Result<Value> {
        self.get_serializer()?.decode(data, format, context)
    }

    fn supports_decoding(&self, format: &str, context: &Context) -> bool {
        self.0
            .upgrade()
            .is_some_and(|serializer| serializer.supports_decoding(format, context))
    }

    fn is_context_aware(&self) -> bool {
        true
    }
}

impl SerializerComponent for WeakSerializer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Internal\\WeakSerializer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }

    fn as_serializer(&self) -> Option<&dyn SerializerInterface> {
        Some(self)
    }

    fn as_encoder(&self) -> Option<&dyn EncoderInterface> {
        Some(self)
    }

    fn as_decoder(&self) -> Option<&dyn DecoderInterface> {
        Some(self)
    }
}
