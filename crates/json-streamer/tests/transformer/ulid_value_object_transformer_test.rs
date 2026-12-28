//! Port of symfony/json-streamer Tests/Transformer/UlidValueObjectTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Transformer/UlidValueObjectTransformerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::transformer::{
    UlidValueObjectTransformer, ValueObjectTransformerInterface,
};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Ulid};

use crate::support::{assert_invalid_argument, options, std_class};

const ULID: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";

fn ulid() -> Ulid {
    Ulid::from_string(ULID.as_bytes()).unwrap()
}

fn value() -> Value {
    UidValue::value(Uid::Ulid(ulid()))
}

fn format_options(format: &str) -> PhpArray {
    options(&[(UlidValueObjectTransformer::FORMAT_KEY, Value::from(format))])
}

#[test]
fn testTransform() {
    let ulid = ulid();
    for (expected, options) in [
        (ULID.to_owned(), PhpArray::new()),
        (
            ulid.to_string(),
            format_options(UlidValueObjectTransformer::FORMAT_CANONICAL),
        ),
        (
            ulid.to_rfc4122(),
            format_options(UlidValueObjectTransformer::FORMAT_RFC4122),
        ),
        (
            ulid.to_base58(),
            format_options(UlidValueObjectTransformer::FORMAT_BASE58),
        ),
        (
            ulid.to_base32(),
            format_options(UlidValueObjectTransformer::FORMAT_BASE32),
        ),
    ] {
        assert_eq!(
            Value::from(expected),
            UlidValueObjectTransformer
                .transform(&value(), &options)
                .unwrap()
        );
    }
}

#[test]
fn testTransformThrowWhenInvalidNativeValue() {
    let error = UlidValueObjectTransformer
        .transform(&std_class(), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The native value must be an instance of \"Symfony\\Component\\Uid\\Ulid\".",
    );
}

#[test]
fn testTransformThrowWhenInvalidFormat() {
    let error = UlidValueObjectTransformer
        .transform(&value(), &format_options("invalid"))
        .unwrap_err();
    assert_invalid_argument(&error, "The \"invalid\" format is not valid.");
}

#[test]
fn testReverseTransform() {
    let actual = UlidValueObjectTransformer
        .reverse_transform(&Value::from(ULID), &PhpArray::new())
        .unwrap();
    assert_eq!(Some(Uid::Ulid(ulid())), UidValue::of(&actual));
}

#[test]
fn testReverseTransformThrowWhenInvalidJsonValue() {
    let error = UlidValueObjectTransformer
        .reverse_transform(&Value::from(42), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(&error, "The JSON value must be a string, \"int\" given.");
}

#[test]
fn testReverseTransformThrowWhenInvalidUlidString() {
    let error = UlidValueObjectTransformer
        .reverse_transform(&Value::from("not a ulid"), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(&error, "The string \"not a ulid\" is not a valid ULID.");
}
