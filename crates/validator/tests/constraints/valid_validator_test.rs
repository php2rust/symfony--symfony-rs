//! Port of ValidValidatorTest.php: a validator from `ValidatorBuilder`
//! with attribute mapping, over the test file's classes (declared with
//! their attributes from PHP's recording).
//!
//! Upstream: symfony/validator Tests/Constraints/ValidValidatorTest.php

use php_value::reflection::engine;
use php_value::{Thrown, Value};
use symfony_validator::ValidatorBuilder;
use symfony_validator::groups::{Group, Groups};
use symfony_validator::validator::ValidatorInterface;

use crate::class_def::{ClassDef, declare_fixtures};
use crate::common::TestResult;

const NS: &str = "Symfony\\Component\\Validator\\Tests\\Constraints\\";

/// `new FooBarBaz()`.
fn foo_bar_baz() -> Result<Value, Thrown> {
    ClassDef::of(&format!("{NS}FooBarBaz")).value(&[])
}

/// `new FooBar()`: `$this->fooBarBaz = new FooBarBaz()`.
fn foo_bar() -> Result<Value, Thrown> {
    ClassDef::of(&format!("{NS}FooBar"))
        .body("__construct", |this, _| {
            this.set("fooBarBaz", foo_bar_baz()?);
            Ok(Value::Null)
        })
        .value(&[])
}

/// `new Foo()`: `$this->fooBar = new FooBar()`.
fn foo() -> Result<Value, Thrown> {
    ClassDef::of(&format!("{NS}Foo"))
        .body("__construct", |this, _| {
            this.set("fooBar", foo_bar()?);
            Ok(Value::Null)
        })
        .value(&[])
}

fn nested() -> Groups {
    Groups::List(vec![Group::from("nested")])
}

#[test]
fn testPropertyPathsArePassedToNestedContexts() -> TestResult {
    declare_fixtures();
    let mut validator_builder = ValidatorBuilder::new();
    let validator = validator_builder
        .enable_attribute_mapping()?
        .get_validator();

    let violations = validator.validate(&foo()?, None, Some(nested()))?;

    assert_eq!(violations.count(), 1);
    assert_eq!(
        violations.get(0)?.get_property_path(),
        "fooBar.fooBarBaz.foo"
    );
    Ok(())
}

#[test]
fn testNullValues() -> TestResult {
    declare_fixtures();
    let mut validator_builder = ValidatorBuilder::new();
    let validator = validator_builder
        .enable_attribute_mapping()?
        .get_validator();

    let foo = foo()?;
    if let Value::Object(object) = &foo {
        engine::write_property(object, "fooBar", Value::Null)?;
    }
    let violations = validator.validate(&foo, None, Some(nested()))?;

    assert_eq!(violations.count(), 0);
    Ok(())
}
