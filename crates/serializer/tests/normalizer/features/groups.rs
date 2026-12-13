//! GroupsTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/GroupsTestTrait.php

use php_value::{PhpArray, Value, php_array};
use symfony_serializer::Component;

use crate::declared::{self, assert_equals};
use crate::normalizer::support::{denormalize, normalize};

fn group_dummy() -> String {
    declared::fixture("Attributes\\GroupDummy")
}

pub fn test_groups_normalize(normalizer: &Component) {
    let obj = declared::new(&group_dummy(), &[]);
    for (setter, value) in [
        ("setFoo", "foo"),
        ("setBar", "bar"),
        ("setQuux", "quux"),
        ("setFooBar", "fooBar"),
        ("setSymfony", "symfony"),
        ("setKevin", "kevin"),
        ("setCoopTilleuls", "coopTilleuls"),
    ] {
        declared::call(&obj, setter, &[value.into()]);
    }
    let obj = Value::Object(obj);

    assert_equals(
        php_array!["bar" => "bar"],
        &normalize(
            normalizer,
            &obj,
            None,
            &php_array!["groups" => php_array!["c"]],
        )
        .unwrap(),
    );
    assert_equals(
        php_array![
            "symfony" => "symfony",
            "foo" => "foo",
            "fooBar" => "fooBar",
            "bar" => "bar",
            "kevin" => "kevin",
            "coopTilleuls" => "coopTilleuls",
        ],
        &normalize(
            normalizer,
            &obj,
            None,
            &php_array!["groups" => php_array!["a", "c"]],
        )
        .unwrap(),
    );
}

pub fn test_groups_denormalize(normalizer: &Component) {
    let obj = declared::new(&group_dummy(), &[]);
    declared::call(&obj, "setFoo", &["foo".into()]);
    let data = php_array!["foo" => "foo", "bar" => "bar"];

    let denormalized = denormalize(
        normalizer,
        data.clone(),
        &group_dummy(),
        None,
        &php_array!["groups" => php_array!["a"]],
    )
    .unwrap();
    assert_equals(Value::Object(obj.clone()), &denormalized);

    declared::call(&obj, "setBar", &["bar".into()]);
    let denormalized = denormalize(
        normalizer,
        data,
        &group_dummy(),
        None,
        &php_array!["groups" => php_array!["a", "b"]],
    )
    .unwrap();
    assert_equals(Value::Object(obj), &denormalized);
}

pub fn test_normalize_no_property_in_group(normalizer: &Component) {
    let obj = declared::new(&group_dummy(), &[]);
    declared::call(&obj, "setFoo", &["foo".into()]);
    assert_equals(
        PhpArray::new(),
        &normalize(
            normalizer,
            &Value::Object(obj),
            None,
            &php_array!["groups" => php_array!["notExist"]],
        )
        .unwrap(),
    );
}
