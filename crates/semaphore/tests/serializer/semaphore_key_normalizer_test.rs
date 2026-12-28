//! Upstream: symfony/semaphore Tests/Serializer/SemaphoreKeyNormalizerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_semaphore::key::CLASS;
use php2rs_rustfony_semaphore::serializer::SemaphoreKeyNormalizer;
use php2rs_rustfony_semaphore::store::redis_store::CLASS as REDIS_STORE;
use php2rs_rustfony_semaphore::{Key, php};
use symfony_serializer::normalizer::{DenormalizerInterface as _, NormalizerInterface as _};

use crate::support::method;

const NOT_NORMALIZABLE: &str =
    "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException";

#[test]
fn testNormalizeAndDenormalize() {
    let key = Key::new(
        method(
            "Serializer\\SemaphoreKeyNormalizerTest",
            "testNormalizeAndDenormalize",
        ),
        5,
        2,
    )
    .unwrap();
    key.set_state(
        REDIS_STORE,
        Value::from(php::base64_encode(&php::random_bytes(32))),
    );
    key.reduce_lifetime(1.0);

    let normalizer = SemaphoreKeyNormalizer::new();
    let context = PhpArray::new();
    let data = normalizer
        .normalize(&key.to_value(), None, &context)
        .unwrap();
    let copy = normalizer
        .denormalize(data, CLASS, None, &context)
        .ok()
        .and_then(|value| Key::from_value(&value))
        .unwrap();

    assert_eq!(5, copy.get_limit());
    assert_eq!(2, copy.get_weight());
    assert_eq!(key.get_state(REDIS_STORE), copy.get_state(REDIS_STORE));
    let delta = key.get_remaining_lifetime().unwrap() - copy.get_remaining_lifetime().unwrap();
    assert!(delta.abs() <= 0.001, "{delta}");
}

/// `$normalizer->denormalize($data, Key::class)`, which must throw a
/// `NotNormalizableValueException`.
fn assert_not_normalizable(data: Value) {
    let e = SemaphoreKeyNormalizer::new()
        .denormalize(data, CLASS, None, &PhpArray::new())
        .unwrap_err();
    assert!(e.is_a(NOT_NORMALIZABLE), "{e:?}");
}

/// A payload of `__serialize()`'s shape.
fn payload(resource: Value, limit: i64, weight: i64) -> Value {
    let mut data = PhpArray::new();
    data.insert("resource", resource);
    data.insert("limit", Value::Int(limit));
    data.insert("weight", Value::Int(weight));
    data.insert("expiringTime", Value::Null);
    data.insert("state", Value::Array(PhpArray::new()));
    Value::Array(data)
}

#[test]
fn testDenormalizeRejectsInvariantViolations() {
    assert_not_normalizable(payload(Value::from("r"), 2, 5));
}

#[test]
fn testDenormalizeRejectsNonArrayPayload() {
    assert_not_normalizable(Value::from("not-an-array"));
}

#[test]
fn testDenormalizeRejectsMissingFields() {
    let mut data = PhpArray::new();
    data.insert("resource", Value::from("r"));
    assert_not_normalizable(Value::Array(data));
}

#[test]
fn testDenormalizeRejectsWrongType() {
    assert_not_normalizable(payload(Value::Null, 1, 1));
}
