//! CustomNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/CustomNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::normalizer::{
    CustomNormalizer, DenormalizerInterface, NormalizerInterface,
};
use php2rs_rustfony_serializer::serializer::Serializer;
use php2rs_rustfony_serializer::{Component, Link, SerializerAwareInterface, SerializerComponent};

use crate::fixtures::{
    DENORMALIZABLE_DUMMY, SCALAR_DUMMY, declare_denormalizable_dummy, fixture, new_scalar_dummy,
};

/// `setUp()`: the normalizer and the serializer it is given (kept alive
/// by the caller: the link is weak).
fn normalizer() -> (CustomNormalizer, Component) {
    let normalizer = CustomNormalizer::new();
    let serializer: Component =
        Serializer::new(Vec::new(), Vec::new(), PhpArray::new()).expect("serializer");
    normalizer.set_serializer(Link::Weak(Arc::downgrade(&serializer)));
    (normalizer, serializer)
}

#[test]
fn testInterface() {
    let (normalizer, _serializer) = normalizer();
    assert!(normalizer.as_normalizer().is_some());
    assert!(normalizer.as_denormalizer().is_some());
    assert!(normalizer.as_serializer_aware().is_some());
}

#[test]
fn testSerialize() {
    let (normalizer, _serializer) = normalizer();
    let obj = Value::Object(new_scalar_dummy());
    fixture(&obj).set("foo", Value::from("foo"));
    fixture(&obj).set("xmlFoo", Value::from("xml"));
    let context = PhpArray::new();
    assert_eq!(
        normalizer.normalize(&obj, Some("json"), &context).unwrap(),
        Value::from("foo")
    );
    assert_eq!(
        normalizer.normalize(&obj, Some("xml"), &context).unwrap(),
        Value::from("xml")
    );
}

#[test]
fn testDeserialize() {
    let (normalizer, _serializer) = normalizer();
    new_scalar_dummy();
    let context = PhpArray::new();
    let obj = normalizer
        .denormalize(Value::from("foo"), SCALAR_DUMMY, Some("xml"), &context)
        .unwrap();
    assert_eq!(fixture(&obj).get("xmlFoo"), Value::from("foo"));
    assert!(fixture(&obj).get("foo").is_null());

    let obj = normalizer
        .denormalize(Value::from("foo"), SCALAR_DUMMY, Some("json"), &context)
        .unwrap();
    assert_eq!(fixture(&obj).get("foo"), Value::from("foo"));
    assert!(fixture(&obj).get("xmlFoo").is_null());
}

#[test]
fn testDenormalizeWithObjectToPopulateUsesProvidedObject() {
    let (normalizer, _serializer) = normalizer();
    let expected = Value::Object(new_scalar_dummy());
    let obj = normalizer
        .denormalize(
            Value::from("foo"),
            SCALAR_DUMMY,
            Some("json"),
            &php_array! {"object_to_populate" => expected.clone()},
        )
        .unwrap();

    assert!(obj.identical(&expected));
    assert_eq!(fixture(&obj).get("foo"), Value::from("foo"));
    assert!(fixture(&obj).get("xmlFoo").is_null());
}

#[test]
fn testSupportsNormalization() {
    let (normalizer, _serializer) = normalizer();
    let context = PhpArray::new();
    assert!(
        normalizer
            .supports_normalization(&Value::Object(new_scalar_dummy()), None, &context)
            .unwrap()
    );
    assert!(
        !normalizer
            .supports_normalization(&StdClass::object(PhpArray::new()), None, &context)
            .unwrap()
    );
}

#[test]
fn testSupportsDenormalization() {
    let (normalizer, _serializer) = normalizer();
    new_scalar_dummy();
    declare_denormalizable_dummy();
    let context = PhpArray::new();
    let empty = Value::Array(PhpArray::new());
    assert!(
        normalizer
            .supports_denormalization(&empty, SCALAR_DUMMY, None, &context)
            .unwrap()
    );
    assert!(
        !normalizer
            .supports_denormalization(&empty, "stdClass", None, &context)
            .unwrap()
    );
    assert!(
        normalizer
            .supports_denormalization(&empty, DENORMALIZABLE_DUMMY, None, &context)
            .unwrap()
    );
}
