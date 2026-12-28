//! AttributesTestTrait.php: `AbstractNormalizer::ATTRIBUTES` and
//! `ALLOW_EXTRA_ATTRIBUTES`.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/AttributesTestTrait.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::Component;

use super::class;
use crate::declared::{self, assert_equals};
use crate::normalizer::support::{denormalize, expect_error, normalize};

fn set(object: &php2rs_compatibility_tools::value::Object, name: &str, value: impl Into<Value>) {
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        object,
        name,
        value.into(),
    )
    .unwrap();
}

pub fn test_attributes_normalize(normalizer: &Component) {
    let object_inner = declared::new(&class("ObjectInner"), &[]);
    set(&object_inner, "foo", "innerFoo");
    set(&object_inner, "bar", "innerBar");

    let object_dummy = declared::new(&class("ObjectDummy"), &[]);
    declared::call(&object_dummy, "setFoo", &["foo".into()]);
    declared::call(&object_dummy, "setBaz", &[true.into()]);
    declared::call(&object_dummy, "setObject", &[Value::Object(object_inner)]);
    let object_dummy = Value::Object(object_dummy);

    let context = php_array!["attributes" => php_array![0 => "foo", 1 => "baz", "object" => php_array!["foo"]]];
    assert_equals(
        php_array!["foo" => "foo", "baz" => true, "object" => php_array!["foo" => "innerFoo"]],
        &normalize(normalizer, &object_dummy, None, &context).unwrap(),
    );

    let context = php_array!["attributes" => php_array!["foo", "baz", "object"]];
    assert_equals(
        php_array![
            "foo" => "foo",
            "baz" => true,
            "object" => php_array!["foo" => "innerFoo", "bar" => "innerBar"],
        ],
        &normalize(normalizer, &object_dummy, None, &context).unwrap(),
    );
}

fn outer_data(bar: &str) -> php2rs_compatibility_tools::value::PhpArray {
    php_array![
        "foo" => "foo",
        "bar" => bar,
        "date" => "2017-02-03",
        "inner" => php_array!["foo" => "innerFoo", "bar" => "innerBar"],
    ]
}

pub fn test_attributes_context_denormalize(normalizer: &Component) {
    let object_inner = declared::new(&class("ObjectInner"), &[]);
    set(&object_inner, "foo", "innerFoo");

    let object_outer = declared::new(&class("ObjectOuter"), &[]);
    set(&object_outer, "bar", "bar");
    declared::call(&object_outer, "setInner", &[Value::Object(object_inner)]);

    let context = php_array!["attributes" => php_array![0 => "bar", "inner" => php_array!["foo"]]];
    assert_equals(
        Value::Object(object_outer),
        &denormalize(
            normalizer,
            outer_data("bar"),
            &class("ObjectOuter"),
            None,
            &context,
        )
        .unwrap(),
    );
}

pub fn test_attributes_context_denormalize_ignore_extra_attributes(normalizer: &Component) {
    let object_inner = declared::new(&class("ObjectInner"), &[]);
    set(&object_inner, "foo", "innerFoo");

    let object_outer = declared::new(&class("ObjectOuter"), &[]);
    declared::call(&object_outer, "setInner", &[Value::Object(object_inner)]);

    let context = php_array!["attributes" => php_array!["inner" => php_array!["foo"]]];
    assert_equals(
        Value::Object(object_outer),
        &denormalize(
            normalizer,
            outer_data("changed"),
            &class("ObjectOuter"),
            None,
            &context,
        )
        .unwrap(),
    );
}

pub fn test_attributes_context_denormalize_exception_extra_attributes(normalizer: &Component) {
    let context = php_array![
        "attributes" => php_array![0 => "bar", "inner" => php_array!["foo"]],
        "allow_extra_attributes" => false,
    ];
    expect_error(
        denormalize(
            normalizer,
            php_array!["bar" => "bar", "inner" => php_array!["foo" => "innerFoo", "bar" => "innerBar"]],
            &class("ObjectOuter"),
            None,
            &context,
        ),
        "ExtraAttributesException",
        None,
    );
}
