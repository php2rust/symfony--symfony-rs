//! Tests/Attribute/AutowireMethodOfTest.php at symfony/dependency-injection
//! 351e4d1b. Names and assertions are PHPUnit's. The reflected parameter
//! is the test method's `?\Closure $dummy`.
//!
//! Upstream: symfony/dependency-injection Tests/Attribute/AutowireMethodOfTest.php

use php_value::vectors::phpunit_equals;
use php_value::{PhpArray, Value};
use symfony_dependency_injection::Reference;
use symfony_dependency_injection::attribute::autowire_method_of::{
    Arguments, build_definition, new,
};
use symfony_dependency_injection::attribute::property;

#[test]
fn testConstructor() {
    let a = new(&Arguments::new("foo")).unwrap();
    let expected = Value::Array(PhpArray::list([Value::from(Reference::new("foo"))]));
    assert!(phpunit_equals(&expected, &property(&a, "value")));
}

#[test]
fn testBuildDefinition() {
    let a = new(&Arguments::new("foo")).unwrap();
    let definition = build_definition(
        &property(&a, "lazy"),
        &property(&a, "value"),
        Some("Closure"),
        "dummy",
        Some("?Closure"),
    );
    let expected = PhpArray::list([Value::Array(PhpArray::list([
        Value::from(Reference::new("foo")),
        Value::from("dummy"),
    ]))]);
    assert!(phpunit_equals(
        &Value::Array(expected),
        &Value::Array(definition.arguments())
    ));
}
