//! ObjectNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/ObjectNormalizerTest.php

use std::sync::Arc;

use php_value::object::StdClass;
use php_value::{PhpArray, Value, php_array};
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, ObjectNormalizer, ObjectNormalizerArgs,
    SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Component, Context, Result, SerializerComponent, Serializer};

use crate::declared::{self, assert_equals};

fn features(name: &str) -> String {
    declared::class(&format!("Normalizer\\Features\\{name}"))
}

/// `Tests/Fixtures/StdClassNormalizer.php`.
#[derive(Debug)]
pub struct StdClassNormalizer;

impl SupportedTypesInterface for StdClassNormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![("stdClass".to_owned(), Some(true))]
    }
}

impl NormalizerInterface for StdClassNormalizer {
    fn normalize(&self, _: &Value, _: Option<&str>, _: &Context) -> Result<Value> {
        Ok(Value::from("string_object"))
    }

    fn supports_normalization(&self, data: &Value, _: Option<&str>, _: &Context) -> Result<bool> {
        Ok(data.as_object().is_some_and(|o| o.class() == "stdClass"))
    }
}

impl SerializerComponent for StdClassNormalizer {
    fn debug_type(&self) -> String {
        declared::fixture("StdClassNormalizer")
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

/// `createNormalizer($defaultContext)`: the normalizer and the serializer
/// that holds it with `StdClassNormalizer` before it.
fn create_normalizer(args: ObjectNormalizerArgs) -> (Arc<ObjectNormalizer>, Arc<Serializer>) {
    declared::declare();
    let normalizer = Arc::new(ObjectNormalizer::new(args).unwrap());
    let component: Component = normalizer.clone();
    let serializer =
        Serializer::new(vec![Arc::new(StdClassNormalizer), component], vec![], PhpArray::new())
            .unwrap();
    (normalizer, serializer)
}

/// `setUp()`.
fn normalizer() -> (Arc<ObjectNormalizer>, Arc<Serializer>) {
    create_normalizer(ObjectNormalizerArgs::default())
}

fn new_object_dummy() -> php_value::Object {
    declared::new(&features("ObjectDummy"), &[])
}

#[test]
fn testNormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = new_object_dummy();
    let object = StdClass::object(PhpArray::new());
    declared::call(&obj, "setFoo", &["foo".into()]);
    php_value::reflection::engine::write_property(&obj, "bar", "bar".into()).unwrap();
    declared::call(&obj, "setBaz", &[true.into()]);
    declared::call(&obj, "setCamelCase", &["camelcase".into()]);
    declared::call(&obj, "setObject", &[object]);
    declared::call(&obj, "setGo", &[true.into()]);

    assert_equals(
        php_array![
            "foo" => "foo",
            "bar" => "bar",
            "baz" => true,
            "fooBar" => "foobar",
            "camelCase" => "camelcase",
            "object" => "string_object",
            "go" => true,
        ],
        &normalizer
            .normalize(&Value::Object(obj), Some("any"), &PhpArray::new())
            .unwrap(),
    );
}

#[test]
fn testDenormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = normalizer
        .denormalize(
            php_array!["foo" => "foo", "bar" => "bar", "baz" => true, "fooBar" => "foobar"].into(),
            &features("ObjectDummy"),
            Some("any"),
            &PhpArray::new(),
        )
        .unwrap();
    let obj = obj.as_object().unwrap();
    assert_equals("foo", &declared::call(obj, "getFoo", &[]));
    assert_equals("bar", &declared::get(obj, "bar"));
    assert_eq!(Value::Bool(true), declared::call(obj, "isBaz", &[]));
}
