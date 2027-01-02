//! Tests/Attribute/AutowireMethodOfTest.php at symfony/dependency-injection
//! v8.2.3. Names and assertions are PHPUnit's. The reflected parameter
//! is the test method's `?\Closure $dummy`.
//!
//! Upstream: symfony/dependency-injection Tests/Attribute/AutowireMethodOfTest.php

use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::Reference;
use php2rs_rustfony_dependency_injection::attribute::autowire_method_of::{
    Arguments, build_definition, new,
};
use php2rs_rustfony_dependency_injection::attribute::property;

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

#[test]
fn testLazyCanBeDisabled() {
    let a = new(&Arguments {
        lazy: Value::Bool(false),
        ..Arguments::new("foo")
    })
    .unwrap();
    let definition = build_definition(
        &property(&a, "lazy"),
        &property(&a, "value"),
        Some("Closure"),
        "dummy",
        Some("?Closure"),
    );
    assert!(!definition.is_lazy());
}
