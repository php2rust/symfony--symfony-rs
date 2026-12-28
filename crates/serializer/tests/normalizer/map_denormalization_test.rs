//! MapDenormalizationTest.php at symfony/serializer. The classes the test
//! file declares are recorded in tests/data/fixtures.json.
//!
//! Upstream: symfony/serializer Tests/Normalizer/MapDenormalizationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::mapping::factory::{
    ClassMetadataFactory, ClassMetadataFactoryInterface,
};
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::mapping::{
    ClassDiscriminatorFromClassMetadata, ClassDiscriminatorMapping, ClassMetadata,
};
use php2rs_rustfony_serializer::normalizer::{
    ArrayDenormalizer, DenormalizerInterface, ObjectNormalizer, ObjectNormalizerArgs,
};
use php2rs_rustfony_serializer::{ClassOrObject, Error, Result, Serializer};
use symfony_property_info::extractor::PhpDocExtractor;

use crate::declared;

fn class(name: &str) -> String {
    declared::class(&format!("Normalizer\\{name}"))
}

/// The anonymous `ClassMetadataFactoryInterface` of `getSerializer()`.
struct LoaderMock;

impl ClassMetadataFactoryInterface for LoaderMock {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        if self.has_metadata_for(value) {
            return Ok(Arc::new(ClassMetadata::new(
                &class("AbstractDummyValue"),
                Some(ClassDiscriminatorMapping::new(
                    "type",
                    vec![
                        ("dummy".to_owned(), class("DummyValue")),
                        ("another-dummy".to_owned(), class("AnotherDummyValue")),
                    ],
                    None,
                )),
            )));
        }
        Err(Error::invalid_argument(""))
    }

    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool {
        matches!(value, ClassOrObject::Class(name) if *name == class("AbstractDummyValue"))
    }
}

fn denormalize(data: PhpArray, name: &str) -> Result<Value> {
    declared::declare();
    let factory = Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )));
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(factory),
        property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
        class_discriminator_resolver: Some(Arc::new(ClassDiscriminatorFromClassMetadata::new(
            Arc::new(LoaderMock),
        ))),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let serializer = Serializer::new(
        vec![Arc::new(normalizer), Arc::new(ArrayDenormalizer::default())],
        Vec::new(),
        PhpArray::new(),
    )
    .unwrap();
    serializer.denormalize(Value::Array(data), &class(name), None, &PhpArray::new())
}

fn object(value: &Value) -> &Object {
    value.as_object().expect("an object")
}

fn is(value: &Value, name: &str) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.instance_of(&class(name)))
}

fn entry(value: &Value, key: &str) -> Value {
    value
        .as_array()
        .expect("an array")
        .get(&Key::from(key))
        .unwrap_or_else(|| panic!("the key {key}"))
        .clone()
}

#[test]
fn testMapOfStringToNullableObject() {
    let data = denormalize(
        php_array!["map" => php_array![
            "assertDummyMapValue" => php_array!["value" => "foo"],
            "assertNull" => Value::Null,
        ]],
        "DummyMapOfStringToNullableObject",
    )
    .unwrap();
    assert!(is(&data, "DummyMapOfStringToNullableObject"));
    let map = declared::get(object(&data), "map");
    assert!(map.as_array().is_some());
    assert!(is(&entry(&map, "assertDummyMapValue"), "DummyValue"));
    assert_eq!(Value::Null, entry(&map, "assertNull"));
}

#[test]
fn testMapOfStringToAbstractNullableObject() {
    let data = denormalize(
        php_array!["map" => php_array!["assertNull" => Value::Null]],
        "DummyMapOfStringToNullableAbstractObject",
    )
    .unwrap();
    assert!(is(&data, "DummyMapOfStringToNullableAbstractObject"));
    let map = declared::get(object(&data), "map");
    assert!(map.as_array().is_some());
    assert_eq!(Value::Null, entry(&map, "assertNull"));
}

#[test]
fn testMapOfStringToObject() {
    let data = denormalize(
        php_array!["map" => php_array![
            "assertDummyMapValue" => php_array!["value" => "foo"],
            "assertEmptyDummyMapValue" => Value::Null,
        ]],
        "DummyMapOfStringToObject",
    )
    .unwrap();
    assert!(is(&data, "DummyMapOfStringToObject"));
    let map = declared::get(object(&data), "map");
    let value = entry(&map, "assertDummyMapValue");
    assert!(is(&value, "DummyValue"));
    declared::assert_equals("foo", &declared::get(object(&value), "value"));
    let empty = entry(&map, "assertEmptyDummyMapValue");
    assert!(is(&empty, "DummyValue"));
    assert_eq!(Value::Null, declared::get(object(&empty), "value"));
}

#[test]
fn testMapOfStringToAbstractObject() {
    let data = denormalize(
        php_array!["map" => php_array![
            "assertDummyMapValue" => php_array!["type" => "dummy", "value" => "foo"],
        ]],
        "DummyMapOfStringToNotNullableAbstractObject",
    )
    .unwrap();
    assert!(is(&data, "DummyMapOfStringToNotNullableAbstractObject"));
    let map = declared::get(object(&data), "map");
    let value = entry(&map, "assertDummyMapValue");
    assert!(is(&value, "DummyValue"));
    declared::assert_equals("foo", &declared::get(object(&value), "value"));
}

#[test]
fn testMapOfStringToAbstractObjectMissingTypeAttribute() {
    let error = denormalize(
        php_array!["map" => php_array!["assertEmptyDummyMapValue" => Value::Null]],
        "DummyMapOfStringToNotNullableAbstractObject",
    )
    .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException"));
    assert_eq!(
        "Type property \"type\" not found for the abstract object \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\AbstractDummyValue\".",
        error.get_message()
    );
}

#[test]
fn testNullableObject() {
    let data = denormalize(
        php_array!["object" => php_array!["value" => "foo"], "nullObject" => Value::Null],
        "DummyNullableObjectValue",
    )
    .unwrap();
    assert!(is(&data, "DummyNullableObjectValue"));
    let value = declared::get(object(&data), "object");
    assert!(is(&value, "DummyValue"));
    declared::assert_equals("foo", &declared::get(object(&value), "value"));
    assert_eq!(Value::Null, declared::get(object(&data), "nullObject"));
}

#[test]
fn testNotNullableObject() {
    let data = denormalize(
        php_array!["object" => php_array!["value" => "foo"], "nullObject" => Value::Null],
        "DummyNotNullableObjectValue",
    )
    .unwrap();
    assert!(is(&data, "DummyNotNullableObjectValue"));
    let value = declared::get(object(&data), "object");
    assert!(is(&value, "DummyValue"));
    declared::assert_equals("foo", &declared::get(object(&value), "value"));
    let null_object = declared::get(object(&data), "nullObject");
    assert!(is(&null_object, "DummyValue"));
    assert_eq!(Value::Null, declared::get(object(&null_object), "value"));
}

#[test]
fn testNullableAbstractObject() {
    let data = denormalize(
        php_array![
            "object" => php_array!["type" => "another-dummy", "value" => "foo"],
            "nullObject" => Value::Null,
        ],
        "DummyNullableAbstractObjectValue",
    )
    .unwrap();
    assert!(is(&data, "DummyNullableAbstractObjectValue"));
    let value = declared::get(object(&data), "object");
    assert!(is(&value, "AnotherDummyValue"));
    declared::assert_equals("foo", &declared::get(object(&value), "value"));
    assert_eq!(Value::Null, declared::get(object(&data), "nullObject"));
}
