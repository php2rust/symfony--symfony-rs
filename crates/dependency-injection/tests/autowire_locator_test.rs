//! Tests/Attribute/AutowireLocatorTest.php at symfony/dependency-injection
//! 351e4d1b. Names and assertions are PHPUnit's; `new
//! AutowireLocator($services)` is `autowire_locator::with_services()`.
//!
//! Upstream: symfony/dependency-injection Tests/Attribute/AutowireLocatorTest.php

use php_value::vectors::phpunit_equals;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::attribute::autowire_locator::with_services;
use symfony_dependency_injection::attribute::property;
use symfony_dependency_injection::{InvalidBehavior, Reference};

fn typed(id: &str, behavior: InvalidBehavior, name: Option<&str>) -> Value {
    Value::from(Reference::typed(
        id,
        id,
        behavior,
        name.map(String::from),
        PhpArray::new(),
    ))
}

#[test]
fn testSimpleLocator() {
    let locator = with_services(&PhpArray::list([Value::from("foo"), Value::from("bar")])).unwrap();
    let expected = ServiceLocatorArgument::new(php_array![
        "foo" => typed("foo", InvalidBehavior::Exception, None),
        "bar" => typed("bar", InvalidBehavior::Exception, None),
    ])
    .to_value();
    assert!(phpunit_equals(&expected, &property(&locator, "value")));
}

#[test]
fn testComplexLocator() {
    let locator = with_services(&php_array![
        0 => "?qux",
        "foo" => "bar",
        "bar" => "?baz",
    ])
    .unwrap();
    let expected = ServiceLocatorArgument::new(php_array![
        "qux" => typed("qux", InvalidBehavior::Ignore, None),
        "foo" => typed("bar", InvalidBehavior::Exception, Some("foo")),
        "bar" => typed("baz", InvalidBehavior::Ignore, Some("bar")),
    ])
    .to_value();
    assert!(phpunit_equals(&expected, &property(&locator, "value")));
}

#[test]
fn testInvalidTypeLocator() {
    let error = with_services(&php_array!["stdClass" => true]).unwrap_err();
    assert!(error.instance_of("InvalidArgumentException"));
    assert_eq!(
        "\"bool\" is not a PHP type for key \"stdClass\".",
        error.message()
    );
}
