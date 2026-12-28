//! Port of symfony/json-streamer Tests/Transformer/DateTimeZoneValueObjectTransformerTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Transformer/DateTimeZoneValueObjectTransformerTest.php

use php2rs_compatibility_tools::date::object::zone_of;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_streamer::transformer::{
    DateTimeZoneValueObjectTransformer, ValueObjectTransformerInterface,
};

use crate::support::{INVALID_ARGUMENT, assert_invalid_argument, std_class, zone};

#[test]
fn testTransform() {
    let transformer = DateTimeZoneValueObjectTransformer;
    for name in ["UTC", "Asia/Tokyo", "Europe/Paris"] {
        assert_eq!(
            Value::from(name),
            transformer
                .transform(&zone(name), &PhpArray::new())
                .unwrap()
        );
    }
}

#[test]
fn testTransformThrowWhenInvalidNativeValue() {
    let error = DateTimeZoneValueObjectTransformer
        .transform(&std_class(), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(
        &error,
        "The native value must be an instance of \"\\DateTimeZone\".",
    );
}

#[test]
fn testReverseTransform() {
    let transformer = DateTimeZoneValueObjectTransformer;
    for name in ["UTC", "Asia/Tokyo", "Europe/Paris"] {
        let zone = transformer
            .reverse_transform(&Value::from(name), &PhpArray::new())
            .unwrap();
        assert_eq!(name, zone_of(&zone).unwrap().get_name());
    }
}

#[test]
fn testReverseTransformThrowWhenInvalidJsonValue() {
    let error = DateTimeZoneValueObjectTransformer
        .reverse_transform(&Value::from(42), &PhpArray::new())
        .unwrap_err();
    assert_invalid_argument(&error, "The JSON value must be a string, \"int\" given.");
}

#[test]
fn testReverseTransformThrowWhenInvalidTimezoneString() {
    let error = DateTimeZoneValueObjectTransformer
        .reverse_transform(&Value::from("Jupiter/Europa"), &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a(INVALID_ARGUMENT), "{error}");
}
