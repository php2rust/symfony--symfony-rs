//! Tests/Argument/TaggedClassMapArgumentTest.php and
//! Tests/Attribute/AutowireClassMapTest.php at symfony/dependency-injection
//! v8.2.3. Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/dependency-injection Tests/Argument/TaggedClassMapArgumentTest.php Tests/Attribute/AutowireClassMapTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_dependency_injection::argument::TaggedClassMapArgument;
use php2rs_rustfony_dependency_injection::attribute::autowire_class_map::{Arguments, new};
use php2rs_rustfony_dependency_injection::attribute::property;

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|&item| item.to_owned()).collect()
}

#[test]
fn testWithIndexAttribute() {
    let argument = TaggedClassMapArgument::new("app.my_tag", Some("key"), strings(&["Foo", "Bar"]));

    assert_eq!("app.my_tag", argument.tag());
    assert_eq!("key", argument.index_attribute());
    assert_eq!(strings(&["Foo", "Bar"]), argument.exclude());
}

#[test]
fn testIndexAttributeDefaultsToTagLastDotSegment() {
    let argument = TaggedClassMapArgument::new("app.my_tag", None, Vec::new());

    assert_eq!("my_tag", argument.index_attribute());
    assert_eq!(argument.exclude(), Vec::<String>::new());
}

#[test]
fn testIndexAttributeDefaultsToTagWithoutDots() {
    let argument = TaggedClassMapArgument::new("my_tag", None, Vec::new());

    assert_eq!("my_tag", argument.index_attribute());
}

#[test]
fn testSetValues() {
    let argument = TaggedClassMapArgument::new("my_tag", None, Vec::new());

    assert!(argument.values().is_empty());

    argument.set_values(php_array!["key" => "Foo"]);

    assert!(Value::from(php_array!["key" => "Foo"]).identical(&Value::from(argument.values())));
}

#[track_caller]
fn assert_value(expected: &TaggedClassMapArgument, attribute: &Value) {
    let value = property(attribute, "value");
    assert!(phpunit_equals(&expected.to_value(), &value), "{value:?}");
}

#[test]
fn testTagOnly() {
    let attribute = new(&Arguments {
        tag: "my_tag".into(),
        ..Arguments::default()
    });

    assert_value(
        &TaggedClassMapArgument::new("my_tag", None, Vec::new()),
        &attribute,
    );
}

/// PHP casts the string `'Foo'` to a list; the arguments have a list.
#[test]
fn testStringExclude() {
    let attribute = new(&Arguments {
        tag: "my_tag".into(),
        index_attribute: Some("key".into()),
        exclude: strings(&["Foo"]),
    });

    assert_value(
        &TaggedClassMapArgument::new("my_tag", Some("key"), strings(&["Foo"])),
        &attribute,
    );
}

#[test]
fn testArrayExclude() {
    let attribute = new(&Arguments {
        tag: "my_tag".into(),
        exclude: strings(&["Foo", "Bar"]),
        ..Arguments::default()
    });

    assert_value(
        &TaggedClassMapArgument::new("my_tag", None, strings(&["Foo", "Bar"])),
        &attribute,
    );
}
