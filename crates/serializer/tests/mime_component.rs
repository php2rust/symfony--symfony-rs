//! symfony/mime's tests that serialize with this component
//! (`testSymfonySerialize`). They live here, not in the mime crate: the
//! serializer depends on symfony-mime.
//!
//! Upstream: none

mod email_test;
mod message_test;

use std::sync::Arc;

use php2rs_compatibility_tools::value::json::{
    JSON_PRETTY_PRINT, JSON_UNESCAPED_SLASHES, decode_object, encode,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpString};
use php2rs_rustfony_serializer::encoder::JsonEncoder;
use php2rs_rustfony_serializer::normalizer::ObjectNormalizer;
use php2rs_rustfony_serializer::normalizer::array_denormalizer::ArrayDenormalizer;
use php2rs_rustfony_serializer::normalizer::mime_message_normalizer::MimeMessageNormalizer;
use php2rs_rustfony_serializer::normalizer::object_normalizer::ObjectNormalizerArgs;
use php2rs_rustfony_serializer::normalizer::property_normalizer::{
    PropertyNormalizer, PropertyNormalizerArgs,
};
use php2rs_rustfony_serializer::{Component, Serializer, mime};
use symfony_property_info::extractor::PhpDocExtractor;

/// The serializer of the tests: `ArrayDenormalizer`,
/// `MimeMessageNormalizer($propertyNormalizer)`, `ObjectNormalizer` and
/// `PropertyNormalizer`, with a `PhpDocExtractor`, and `JsonEncoder`.
fn serializer() -> Arc<Serializer> {
    mime::declare();
    let extractor = Arc::new(PhpDocExtractor::default());
    let property_normalizer: Component = Arc::new(
        PropertyNormalizer::new(PropertyNormalizerArgs {
            property_type_extractor: Some(extractor.clone()),
            ..PropertyNormalizerArgs::default()
        })
        .unwrap(),
    );
    Serializer::new(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            Arc::new(MimeMessageNormalizer::new(property_normalizer.clone()).unwrap()),
            Arc::new(
                ObjectNormalizer::new(ObjectNormalizerArgs {
                    property_type_extractor: Some(extractor),
                    ..ObjectNormalizerArgs::default()
                })
                .unwrap(),
            ),
            property_normalizer,
        ],
        vec![Arc::new(JsonEncoder::default())],
        PhpArray::new(),
    )
    .unwrap()
}

/// `json_encode(json_decode($json), \JSON_PRETTY_PRINT |
/// \JSON_UNESCAPED_SLASHES)`.
fn pretty(json: &PhpString) -> String {
    let value = decode_object(json.as_bytes(), 512, false).unwrap();
    encode(&value, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES, 512)
        .unwrap()
        .json
        .unwrap()
}
