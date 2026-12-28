//! Upstream: symfony/lock Tests/Serializer/LockKeyNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::key::CLASS;
use php2rs_rustfony_lock::serializer::LockKeyNormalizer;
use php2rs_rustfony_lock::store::in_memory_store;
use symfony_serializer::encoder::xml_encoder::XmlEncoder;
use symfony_serializer::normalizer::{DenormalizerInterface, NormalizerInterface};
use symfony_serializer::{Component, Serializer, SerializerInterface};

use crate::support::method;

fn assert_lifetimes_close(key: &Key, copy: &Key) {
    let delta = key.get_remaining_lifetime().unwrap() - copy.get_remaining_lifetime().unwrap();
    assert!(delta.abs() <= 0.001, "{delta}");
}

#[test]
fn testNormalizeAndDenormalize() {
    let key = Key::new(method(
        "Serializer\\LockKeyNormalizerTest",
        "testNormalizeAndDenormalize",
    ));
    key.reduce_lifetime(1.0);
    key.set_state("foo", Value::from("bar"));

    let normalizer = LockKeyNormalizer::new();
    let context = PhpArray::new();
    let data = normalizer
        .normalize(&key.to_value(), None, &context)
        .unwrap();
    let copy = normalizer
        .denormalize(data, CLASS, None, &context)
        .ok()
        .and_then(|value| Key::from_value(&value))
        .unwrap();
    assert_eq!(key.get_state("foo"), copy.get_state("foo"));
    assert_lifetimes_close(&key, &copy);
}

#[test]
fn testDenormalizeXml() {
    let normalizers: Vec<Component> = vec![Arc::new(LockKeyNormalizer::new())];
    let encoders: Vec<Component> = vec![Arc::new(XmlEncoder::default())];
    let serializer = Serializer::new(normalizers, encoders, PhpArray::new()).unwrap();
    let context = PhpArray::new();
    let resource = method("Serializer\\LockKeyNormalizerTest", "testDenormalizeXml");

    let xml = serializer
        .serialize(&Key::new(&resource).to_value(), "xml", &context)
        .unwrap();
    let copy = serializer
        .deserialize(&Value::String(xml), CLASS, "xml", &context)
        .ok()
        .and_then(|value| Key::from_value(&value))
        .unwrap();
    assert_eq!(resource, copy.to_string());
    assert_eq!(None, copy.get_remaining_lifetime());

    let key = Key::new(&resource);
    key.reduce_lifetime(1.0);
    key.set_state(in_memory_store::CLASS, Value::from("token"));

    let xml = serializer
        .serialize(&key.to_value(), "xml", &context)
        .unwrap();
    let copy = serializer
        .deserialize(&Value::String(xml), CLASS, "xml", &context)
        .ok()
        .and_then(|value| Key::from_value(&value))
        .unwrap();
    assert_eq!(
        Some(Value::from("token")),
        copy.get_state(in_memory_store::CLASS)
    );
    assert_lifetimes_close(&key, &copy);
}

#[test]
fn testNormalizingUnserializableLockThrows() {
    let key = Key::new(method(
        "Serializer\\LockKeyNormalizerTest",
        "testNormalizingUnserializableLockThrows",
    ));
    key.mark_unserializable();

    let normalizer = LockKeyNormalizer::new();

    let e = normalizer
        .normalize(&key.to_value(), None, &PhpArray::new())
        .unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\UnserializableKeyException"),
        "{e:?}"
    );
}
