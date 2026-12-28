//! IgnoredAttributesTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/IgnoredAttributesTestTrait.php

use php2rs_compatibility_tools::value::{Object, Value, php_array};
use php2rs_rustfony_serializer::Component;

use super::class;
use crate::declared::{self, assert_equals};
use crate::normalizer::support::{denormalize, normalize};

fn set(object: &Object, name: &str, value: impl Into<Value>) {
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        object,
        name,
        value.into(),
    )
    .unwrap();
}

pub fn test_ignored_attributes_normalize(normalizer: &Component) {
    let object_inner = declared::new(&class("ObjectInner"), &[]);
    set(&object_inner, "foo", "innerFoo");
    set(&object_inner, "bar", "innerBar");

    let object_outer = declared::new(&class("ObjectOuter"), &[]);
    set(&object_outer, "foo", "foo");
    set(&object_outer, "bar", "bar");
    declared::call(&object_outer, "setInner", &[Value::Object(object_inner)]);
    let object_outer = Value::Object(object_outer);

    assert_equals(
        php_array![
            "foo" => "foo",
            "inner" => php_array!["foo" => "innerFoo"],
            "date" => Value::Null,
            "inners" => Value::Null,
        ],
        &normalize(
            normalizer,
            &object_outer,
            None,
            &php_array!["ignored_attributes" => php_array!["bar"]],
        )
        .unwrap(),
    );
    assert_equals(
        php_array!["bar" => "bar", "date" => Value::Null, "inners" => Value::Null],
        &normalize(
            normalizer,
            &object_outer,
            None,
            &php_array!["ignored_attributes" => php_array!["foo", "inner"]],
        )
        .unwrap(),
    );
}

pub fn test_ignored_attributes_context_denormalize(normalizer: &Component) {
    let object_outer = declared::new(&class("ObjectOuter"), &[]);
    set(&object_outer, "bar", "bar");
    assert_equals(
        Value::Object(object_outer),
        &denormalize(
            normalizer,
            php_array![
                "foo" => "foo",
                "bar" => "bar",
                "inner" => php_array!["foo" => "innerFoo", "bar" => "innerBar"],
            ],
            &class("ObjectOuter"),
            None,
            &php_array!["ignored_attributes" => php_array!["foo", "inner"]],
        )
        .unwrap(),
    );
}

pub fn test_ignored_attributes_context_denormalize_case_variants(normalizer: &Component) {
    let object_outer = declared::new(&class("ObjectOuter"), &[]);
    set(&object_outer, "bar", "bar");
    assert_equals(
        Value::Object(object_outer),
        &denormalize(
            normalizer,
            php_array!["FOO" => "foo", "Foo" => "foo", "bar" => "bar"],
            &class("ObjectOuter"),
            None,
            &php_array!["ignored_attributes" => php_array!["foo"]],
        )
        .unwrap(),
    );
}

pub fn test_ignored_attributes_context_denormalize_inherit(normalizer: &Component) {
    let object_inner = declared::new(&class("ObjectInner"), &[]);
    set(&object_inner, "foo", "innerFoo");
    let object_outer = declared::new(&class("ObjectOuter"), &[]);
    set(&object_outer, "foo", "foo");
    declared::call(&object_outer, "setInner", &[Value::Object(object_inner)]);
    assert_equals(
        Value::Object(object_outer),
        &denormalize(
            normalizer,
            php_array![
                "foo" => "foo",
                "bar" => "bar",
                "inner" => php_array!["foo" => "innerFoo", "bar" => "innerBar"],
            ],
            &class("ObjectOuter"),
            None,
            &php_array!["ignored_attributes" => php_array!["bar"]],
        )
        .unwrap(),
    );
}
