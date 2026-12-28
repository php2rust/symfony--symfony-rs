//! Port of Symfony\Component\KeyManagement\Serializer\EnvelopeNormalizer.php
//! (feature `serializer`): an [`Envelope`] as a base64 string, which any
//! structured format can carry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Serializer/EnvelopeNormalizer.php

use php2rs_compatibility_tools::value::{Key, Value, base64};
use symfony_serializer::exception::Error;
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Context, Result, SerializerComponent};

use crate::envelope::Envelope;
use crate::exception::{INVALID_ARGUMENT, is_a};

/// `final class EnvelopeNormalizer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct EnvelopeNormalizer;

impl EnvelopeNormalizer {
    /// `EnvelopeNormalizer::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Serializer\\EnvelopeNormalizer";
}

fn envelope_of(data: &Value) -> Option<&Envelope> {
    data.as_object()?.downcast_ref::<Envelope>()
}

impl SupportedTypesInterface for EnvelopeNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(Envelope::CLASS.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for EnvelopeNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        let envelope = envelope_of(data).ok_or_else(|| {
            Error::invalid_argument(format!(
                "The \"{}\" normalizer expects an instance of \"{}\", \"{}\" given.",
                Self::CLASS,
                Envelope::CLASS,
                data.debug_type()
            ))
        })?;
        Ok(Value::string(base64::encode(
            envelope.to_bytes().as_bytes(),
        )))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(envelope_of(data).is_some())
    }
}

impl DenormalizerInterface for EnvelopeNormalizer {
    fn denormalize(
        &self,
        data: Value,
        _ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let refused = |message: String| {
            let path = context
                .get(&Key::from("deserialization_path"))
                .and_then(Value::to_php_string)
                .map(|path| path.to_string_lossy().into_owned());
            Error::for_unexpected_data_type(message, &data, &["string"], path.as_deref(), false)
        };
        let Some(bytes) = data
            .as_string()
            .and_then(|text| base64::decode_strict(text.as_bytes()))
        else {
            return Err(refused(
                "The Envelope normalizer expects a base64-encoded string.".to_owned(),
            ));
        };
        match Envelope::from_bytes(&bytes) {
            Ok(envelope) => Ok(Value::new_object(envelope)),
            Err(e) if is_a(&e, INVALID_ARGUMENT) => {
                Err(refused(e.message.to_string_lossy().into_owned()))
            }
            Err(e) => Err(Error::php(e)),
        }
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(ty == Envelope::CLASS)
    }
}

impl SerializerComponent for EnvelopeNormalizer {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
