//! ObjectToPopulateTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/ObjectToPopulateTestTrait.php

use php2rs_compatibility_tools::value::{Object, Value, php_array};
use php2rs_rustfony_serializer::Component;

use super::class;
use crate::declared::{self, assert_equals};
use crate::normalizer::support::denormalize;

fn set(object: &Object, name: &str, value: impl Into<Value>) {
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        object,
        name,
        value.into(),
    )
    .unwrap();
}

fn read(object: &Object, name: &str) -> Value {
    php2rs_compatibility_tools::value::reflection::engine::read_property(object, name).unwrap()
}

pub fn test_object_to_populate(denormalizer: &Component) {
    let dummy = declared::new(&class("ObjectDummy"), &[]);
    set(&dummy, "bar", "bar");
    let obj = denormalize(
        denormalizer,
        php_array!["foo" => "foo"],
        &class("ObjectDummy"),
        None,
        &php_array!["object_to_populate" => Value::Object(dummy.clone())],
    )
    .unwrap();
    assert_equals(Value::Object(dummy), &obj);
    let obj = obj.as_object().unwrap();
    assert_equals("foo", &declared::call(obj, "getFoo", &[]));
    assert_equals("bar", &read(obj, "bar"));
}

pub fn test_object_to_populate_with_proxy(denormalizer: &Component) {
    let proxy_dummy = declared::new(&declared::fixture("ProxyDummy"), &[]);
    denormalize(
        denormalizer,
        php_array!["foo" => "bar"],
        &declared::fixture("ToBeProxyfiedDummy"),
        None,
        &php_array!["object_to_populate" => Value::Object(proxy_dummy.clone())],
    )
    .unwrap();
    assert_eq!(
        Value::from("bar"),
        declared::call(&proxy_dummy, "getFoo", &[])
    );
}

pub fn test_deep_object_to_populate(denormalizer: &Component) {
    let child = declared::new(&declared::fixture("DeepObjectPopulateChildDummy"), &[]);
    set(&child, "bar", "bar-old");
    set(&child, "foo", "foo-old");
    let parent = declared::new(&declared::fixture("DeepObjectPopulateParentDummy"), &[]);
    declared::call(&parent, "setChild", &[Value::Object(child)]);

    denormalize(
        denormalizer,
        php_array!["child" => php_array!["bar" => "bar-new"]],
        &declared::fixture("DeepObjectPopulateParentDummy"),
        None,
        &php_array!["object_to_populate" => Value::Object(parent.clone()), "deep_object_to_populate" => true],
    )
    .unwrap();
    let child = declared::call(&parent, "getChild", &[]);
    let child = child.as_object().unwrap();
    assert_eq!(Value::from("bar-new"), read(child, "bar"));
    assert_eq!(Value::from("foo-old"), read(child, "foo"));
}
