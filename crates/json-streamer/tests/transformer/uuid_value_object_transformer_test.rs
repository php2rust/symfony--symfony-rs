//! Port of symfony/json-streamer Tests/Transformer/UuidValueObjectTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Transformer/UuidValueObjectTransformerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::transformer::{
    UuidValueObjectTransformer, ValueObjectTransformerInterface,
};
use rstest::rstest;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Uuid};

use crate::support::{assert_invalid_argument, options, std_class};

const UUID: &str = "a7613e0a-5986-4f29-b3f8-3b6f8e5e6b40";

fn uuid() -> Uuid {
    Uuid::from_string(UUID.as_bytes()).unwrap()
}

fn value() -> Value {
    UidValue::value(Uid::Uuid(uuid()))
}

fn format_options(format: &str) -> PhpArray {
    options(&[(UuidValueObjectTransformer::FORMAT_KEY, Value::from(format))])
}

#[test]
fn testTransform() {
    let uuid = uuid();
    for (expected, options) in [
        (UUID.to_owned(), PhpArray::new()),
        (
            uuid.to_string(),
            format_options(UuidValueObjectTransformer::FORMAT_CANONICAL),
        ),
        (
            uuid.to_rfc4122(),
            format_options(UuidValueObjectTransformer::FORMAT_RFC4122),
        ),
        (
            uuid.to_base58(),
            format_options(UuidValueObjectTransformer::FORMAT_BASE58),
        ),
        (
            uuid.to_base32(),
            format_options(UuidValueObjectTransformer::FORMAT_BASE32),
        ),
    ] {
        assert_eq!(
            Value::from(expected),
            UuidValueObjectTransformer
                .transform(&value(), &options)
                .unwrap()
        );
    }
}

#[test]
fn testTransformThrowWhenInvalidNativeValue() {
    let error = UuidValueObjectTransformer
        .transform(&std_class(), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The native value must be an instance of \"Symfony\\Component\\Uid\\Uuid\".",
    );
}

#[test]
fn testTransformThrowWhenInvalidFormat() {
    let error = UuidValueObjectTransformer
        .transform(&value(), &format_options("invalid"))
        .unwrap_err();
    assert_invalid_argument(&error, "The \"invalid\" format is not valid.");
}

#[rstest]
#[case("UuidV4", "a7613e0a-5986-4f29-b3f8-3b6f8e5e6b40")]
#[case("UuidV7", "018f7a5e-3c1e-7a4e-8b1a-2c3d4e5f6a7b")]
fn testReverseTransform(#[case] expected_class: &str, #[case] string: &str) {
    let actual = UuidValueObjectTransformer
        .reverse_transform(&Value::from(string), &PhpArray::new())
        .unwrap();
    let object = actual.as_object().unwrap();
    assert!(object.instance_of(&format!("Symfony\\Component\\Uid\\{expected_class}")));
    assert_eq!(
        Some(Uid::Uuid(Uuid::from_string(string.as_bytes()).unwrap())),
        UidValue::of(&actual)
    );
}

#[test]
fn testReverseTransformThrowWhenInvalidJsonValue() {
    let error = UuidValueObjectTransformer
        .reverse_transform(&Value::from(42), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(&error, "The JSON value must be a string, \"int\" given.");
}

#[test]
fn testReverseTransformThrowWhenInvalidUuidString() {
    let error = UuidValueObjectTransformer
        .reverse_transform(&Value::from("not a uuid"), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(&error, "The string \"not a uuid\" is not a valid UUID.");
}
