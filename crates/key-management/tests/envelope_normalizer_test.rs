//! `EnvelopeNormalizer`.
//!
//! Upstream: symfony/key-management Tests/Serializer/EnvelopeNormalizerTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, base64, php_array};
use php2rs_rustfony_key_management::Envelope;
use php2rs_rustfony_key_management::serializer::EnvelopeNormalizer;
use symfony_serializer::Result;
use symfony_serializer::normalizer::{
    DenormalizerInterface as _, NormalizerInterface as _, SupportedTypesInterface as _,
};

use crate::support::random;

const CIPHERTEXT: &str = "Symfony\\Component\\KeyManagement\\Ciphertext";
const EXCEPTION: &str = "Symfony\\Component\\Serializer\\Exception\\";

fn envelope() -> Envelope {
    Envelope::self_contained("app-key", random(48), random(12), random(16), random(64)).unwrap()
}

fn normalize(data: &Value) -> Result<Value> {
    EnvelopeNormalizer.normalize(data, None, &PhpArray::new())
}

fn denormalize(data: impl Into<Value>) -> Result<Value> {
    EnvelopeNormalizer.denormalize(data.into(), Envelope::CLASS, None, &PhpArray::new())
}

#[track_caller]
fn assert_refused(class: &str, result: Result<Value>) {
    assert_eq!(
        format!("{EXCEPTION}{class}"),
        result.unwrap_err().class_name()
    );
}

#[test]
fn testGetSupportedTypes() {
    assert_eq!(
        vec![(Envelope::CLASS.to_owned(), Some(true))],
        EnvelopeNormalizer.get_supported_types(None)
    );
}

#[test]
fn testSupportsOnlyEnvelopes() {
    let context = PhpArray::new();
    let normalizes = |data: &Value| {
        EnvelopeNormalizer
            .supports_normalization(data, None, &context)
            .unwrap()
    };
    assert!(normalizes(&Value::new_object(envelope())));
    assert!(!normalizes(&Value::new_object(StdClass::default())));
    assert!(!normalizes(&Value::string("plain string")));

    let denormalizes = |class: &str| {
        EnvelopeNormalizer
            .supports_denormalization(&Value::string("whatever"), class, None, &context)
            .unwrap()
    };
    assert!(denormalizes(Envelope::CLASS));
    assert!(!denormalizes(CIPHERTEXT));
}

#[test]
fn testNormalizeProducesBase64String() {
    let envelope = envelope();
    let expected = base64::encode(envelope.to_bytes().as_bytes());
    assert_eq!(
        Value::string(expected),
        normalize(&Value::new_object(envelope)).unwrap()
    );
}

#[test]
fn testDenormalizeRoundTrip() {
    let envelope = envelope();
    let recovered = denormalize(normalize(&Value::new_object(envelope.clone())).unwrap()).unwrap();
    assert_eq!(
        Some(&envelope),
        recovered.as_object().unwrap().downcast_ref::<Envelope>()
    );
}

#[test]
fn testNormalizeRejectsAnythingButAnEnvelope() {
    assert_refused(
        "InvalidArgumentException",
        normalize(&Value::new_object(StdClass::default())),
    );
}

#[test]
fn testDenormalizeRejectsNonStringInput() {
    assert_refused(
        "NotNormalizableValueException",
        denormalize(php_array!["not", "a", "string"]),
    );
}

#[test]
fn testDenormalizeRejectsInvalidBase64() {
    assert_refused(
        "NotNormalizableValueException",
        denormalize("$$$not-base64$$$"),
    );
}

#[test]
fn testDenormalizeRejectsMalformedFrame() {
    assert_refused(
        "NotNormalizableValueException",
        denormalize(base64::encode(b"not-an-envelope")),
    );
}
