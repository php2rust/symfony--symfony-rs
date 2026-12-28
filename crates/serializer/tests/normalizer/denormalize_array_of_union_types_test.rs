//! DenormalizeArrayOfUnionTypesTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/DenormalizeArrayOfUnionTypesTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::normalizer::{
    ArrayDenormalizer, DenormalizerInterface, ObjectNormalizer, ObjectNormalizerArgs,
};
use php2rs_rustfony_serializer::php::ArrayExt;
use php2rs_rustfony_serializer::{Result, Serializer};
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};

use crate::declared;
use crate::normalizer::support::{component, ctx, expect_error, serializer};

/// `setUp()`.
fn denormalizer() -> Arc<Serializer> {
    declared::declare();
    let property_type_extractor = PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(PhpDocExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    );
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_type_extractor: Some(Arc::new(property_type_extractor)),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    serializer(vec![
        component(normalizer),
        Arc::new(ArrayDenormalizer::default()),
    ])
}

/// `$this->denormalizer->denormalize($data, $class::class)`.
fn denormalize(data: PhpArray, class: &str) -> Result<Value> {
    denormalizer().denormalize(data.into(), &declared::fixture(class), None, &ctx())
}

/// `$result->items`.
fn items(result: &Value) -> PhpArray {
    let items = declared::get(result.as_object().unwrap(), "items");
    items.as_array().unwrap().clone()
}

/// Whether the value is a `$class` whose `$property` is `$expected`.
#[track_caller]
fn assert_dummy(value: Option<&Value>, class: &str, property: &str, expected: bool) {
    let object = value.and_then(Value::as_object).expect("an object");
    assert_eq!(declared::fixture(class), object.class());
    assert_eq!(Value::Bool(expected), declared::get(object, property));
}

#[test]
fn testDenormalizeDirectUnionType() {
    let result = denormalize(
        php_array!["fooOrBar" => php_array!["bar" => true]],
        "UnionTypeContainerDummy",
    )
    .unwrap();
    let object = result.as_object().unwrap();
    assert_eq!(declared::fixture("UnionTypeContainerDummy"), object.class());
    let foo_or_bar = declared::get(object, "fooOrBar");
    assert_dummy(Some(&foo_or_bar), "UnionTypeBarDummy", "bar", true);
}

#[test]
fn testDenormalizeArrayOfUnionTypes() {
    let result = denormalize(
        php_array!["items" => php_array![
            php_array!["foo" => true],
            php_array!["bar" => true],
            php_array!["foo" => false],
        ]],
        "ArrayOfUnionTypeContainerDummy",
    )
    .unwrap();
    let items = items(&result);
    assert_eq!(3, items.len());
    assert_dummy(items.get(&0.into()), "UnionTypeFooDummy", "foo", true);
    assert_dummy(items.get(&1.into()), "UnionTypeBarDummy", "bar", true);
    assert_dummy(items.get(&2.into()), "UnionTypeFooDummy", "foo", false);
}

#[test]
fn testDenormalizeArrayOfNullableUnionTypes() {
    let result = denormalize(
        php_array!["items" => php_array![
            php_array!["foo" => true],
            Value::Null,
            php_array!["bar" => false],
        ]],
        "NullableArrayOfUnionTypeContainerDummy",
    )
    .unwrap();
    let items = items(&result);
    assert_dummy(items.get(&0.into()), "UnionTypeFooDummy", "foo", true);
    assert_eq!(Some(&Value::Null), items.get(&1.into()));
    assert_dummy(items.get(&2.into()), "UnionTypeBarDummy", "bar", false);
}

#[test]
fn testDenormalizeStringKeyedArrayOfUnionTypes() {
    let result = denormalize(
        php_array!["items" => php_array![
            "first" => php_array!["foo" => true],
            "second" => php_array!["bar" => true],
        ]],
        "StringKeyedArrayOfUnionTypeContainerDummy",
    )
    .unwrap();
    let items = items(&result);
    assert_eq!(2, items.len());
    assert_dummy(items.get_str("first"), "UnionTypeFooDummy", "foo", true);
    assert_dummy(items.get_str("second"), "UnionTypeBarDummy", "bar", true);
}

#[test]
fn testDenormalizeStringKeyedArrayWithInvalidKeyTypeThrows() {
    expect_error(
        denormalize(
            php_array!["items" => php_array![php_array!["foo" => true]]],
            "StringKeyedArrayOfUnionTypeContainerDummy",
        ),
        "NotNormalizableValueException",
        Some("The type of the key \"0\" must be \"string\" (\"int\" given)."),
    );
}

#[test]
fn testDenormalizeArrayOfScalarUnionTypes() {
    let result = denormalize(
        php_array!["items" => php_array![1, "two"]],
        "ArrayOfScalarUnionTypeContainerDummy",
    )
    .unwrap();
    assert_eq!(php_array![1, "two"], items(&result));
}

#[test]
fn testDenormalizeArrayOfScalarUnionTypesRejectsUnmatchedElements() {
    expect_error(
        denormalize(
            php_array!["items" => php_array![1.5]],
            "ArrayOfScalarUnionTypeContainerDummy",
        ),
        "NotNormalizableValueException",
        None,
    );
}

#[test]
fn testDenormalizeArrayOfUnknownClassUnionTypesRejectsElements() {
    expect_error(
        denormalize(
            php_array!["items" => php_array![php_array!["foo" => true]]],
            "ArrayOfUnknownClassUnionTypeContainerDummy",
        ),
        "NotNormalizableValueException",
        None,
    );
}

#[test]
fn testDenormalizeNonArrayDataThrows() {
    expect_error(
        denormalize(
            php_array!["items" => "not an array"],
            "ArrayOfUnionTypeContainerDummy",
        ),
        "NotNormalizableValueException",
        Some(&format!(
            "The type of the \"items\" attribute for class \"{}\" must be one of \"array\" (\"string\" given).",
            declared::fixture("ArrayOfUnionTypeContainerDummy")
        )),
    );
}
