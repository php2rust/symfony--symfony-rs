//! GroupsTestTrait.php.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/GroupsTestTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::Component;

use crate::declared::{self, assert_equals};
use crate::normalizer::support::{denormalize, normalize, serializer};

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

/// Whether the normalized `new $class()` has exactly the properties.
#[track_caller]
fn assert_normalized_properties(
    expected: &[&str],
    normalizer: &Component,
    class: &str,
    context: &PhpArray,
) {
    let data = normalize(normalizer, &declared::value(class, &[]), None, context).unwrap();
    let mut actual: Vec<String> = data
        .as_array()
        .unwrap()
        .iter()
        .map(|(key, _)| String::from_utf8_lossy(&key.bytes()).into_owned())
        .collect();
    actual.sort();
    let mut expected = expected.to_vec();
    expected.sort_unstable();
    assert_eq!(expected, actual);
}

fn default_groups_dummy() -> String {
    declared::fixture("Attributes\\DefaultGroupsDummy")
}

pub fn test_normalize_with_default_groups(normalizer: &Component) {
    const GROUP_A: &[&str] = &["foo", "fooBar", "symfony", "kevin", "coopTilleuls"];
    const ALL: &[&str] = &[
        "bar",
        "foo",
        "fooBar",
        "symfony",
        "quux",
        "default",
        "className",
        "kevin",
        "coopTilleuls",
    ];

    assert_normalized_properties(
        GROUP_A,
        normalizer,
        &group_dummy(),
        &php_array!["groups" => php_array!["a"]],
    );
    assert_normalized_properties(ALL, normalizer, &group_dummy(), &PhpArray::new());
    assert_normalized_properties(
        ALL,
        normalizer,
        &group_dummy(),
        &php_array!["groups" => PhpArray::new()],
    );
    assert_normalized_properties(
        ALL,
        normalizer,
        &group_dummy(),
        &php_array!["groups" => php_array!["*"]],
    );
    assert_normalized_properties(
        &["default"],
        normalizer,
        &group_dummy(),
        &php_array!["groups" => php_array!["Default"]],
    );
    assert_normalized_properties(
        &["className"],
        normalizer,
        &group_dummy(),
        &php_array!["groups" => php_array!["GroupDummy"]],
    );
    assert_normalized_properties(
        GROUP_A,
        normalizer,
        &group_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => php_array!["a"]],
    );
    assert_normalized_properties(
        ALL,
        normalizer,
        &group_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => PhpArray::new()],
    );
    assert_normalized_properties(
        ALL,
        normalizer,
        &group_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => php_array!["*"]],
    );
    assert_normalized_properties(
        &["default", "className"],
        normalizer,
        &group_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => php_array!["Default"]],
    );
    assert_normalized_properties(
        &["default", "className"],
        normalizer,
        &group_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => php_array!["GroupDummy"]],
    );
}

pub fn test_normalize_with_default_groups_and_ungrouped_property(normalizer: &Component) {
    // Ungrouped properties match Default and class-short-name groups when the flag is on.
    assert_normalized_properties(
        &["noGroup", "defaultGroup", "classGroup"],
        normalizer,
        &default_groups_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => php_array!["Default"]],
    );
    assert_normalized_properties(
        &["noGroup", "defaultGroup", "classGroup"],
        normalizer,
        &default_groups_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => php_array!["DefaultGroupsDummy"]],
    );

    // Custom groups alone exclude ungrouped properties even when the flag is on.
    assert_normalized_properties(
        &["customGroup"],
        normalizer,
        &default_groups_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => php_array!["custom"]],
    );
    assert_normalized_properties(
        &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        normalizer,
        &default_groups_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => PhpArray::new()],
    );
}

pub fn test_normalize_with_default_groups_and_custom_groups(normalizer: &Component) {
    assert_normalized_properties(
        &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        normalizer,
        &default_groups_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => php_array!["Default", "custom"]],
    );
    assert_normalized_properties(
        &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        normalizer,
        &default_groups_dummy(),
        &php_array!["enable_default_groups" => true, "groups" => php_array!["DefaultGroupsDummy", "custom"]],
    );
}

pub fn test_normalize_nested_objects_with_default_groups_and_custom_groups(normalizer: &Component) {
    let _serializer = serializer(vec![normalizer.clone()]);

    let conference = declared::new(
        &declared::fixture("Attributes\\DefaultGroupsConferenceDummy"),
        &[],
    );
    let talk = declared::value(
        &declared::fixture("Attributes\\DefaultGroupsTalkDummy"),
        &[],
    );
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        &conference,
        "talks",
        php_array![talk].into(),
    )
    .unwrap();
    let conference = Value::Object(conference);

    let data = normalize(
        normalizer,
        &conference,
        None,
        &php_array!["enable_default_groups" => true, "groups" => php_array!["Default"]],
    )
    .unwrap();
    let expected = Value::from(php_array!["name" => "SymfonyCon"]);
    assert!(expected.identical(&data), "{data:?}");

    let data = normalize(
        normalizer,
        &conference,
        None,
        &php_array!["enable_default_groups" => true, "groups" => php_array!["Default", "detail"]],
    )
    .unwrap();
    let expected = Value::from(php_array![
        "name" => "SymfonyCon",
        "talks" => php_array![php_array!["title" => "Keynote"]],
    ]);
    assert!(expected.identical(&data), "{data:?}");
}
