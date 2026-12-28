//! Tests/Attribute/AutowireTest.php at symfony/dependency-injection
//! 7e8d8611. Names and assertions are PHPUnit's; `new Autowire(...)` is
//! `attribute::autowire::new()` with the named arguments as the fields of
//! its `Arguments`.
//!
//! Upstream: symfony/dependency-injection Tests/Attribute/AutowireTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_dependency_injection::Reference;
use php2rs_rustfony_dependency_injection::attribute::autowire::{Arguments, new};
use php2rs_rustfony_dependency_injection::attribute::{AUTOWIRE, property};
use rstest::rstest;
use symfony_expression_language::Expression;

const LOGIC: &str = "Symfony\\Component\\DependencyInjection\\Exception\\LogicException";

fn value(arguments: Arguments) -> Value {
    property(&new(AUTOWIRE, arguments).unwrap(), "value")
}

#[rstest]
#[case::service_and_expression(Arguments { service: Some("id".into()), expression: Some("expr".into()), ..Arguments::default() })]
#[case::env_and_param(Arguments { env: Some("ENV".into()), param: Some("param".into()), ..Arguments::default() })]
#[case::value_and_expression(Arguments { value: Some(Value::from("some-value")), expression: Some("expr".into()), ..Arguments::default() })]
fn testCanOnlySetOneParameter(#[case] arguments: Arguments) {
    let error = new(AUTOWIRE, arguments).unwrap_err();
    assert!(error.instance_of(LOGIC));
}

#[test]
fn testMustSetOneParameter() {
    let error = new(AUTOWIRE, Arguments::default()).unwrap_err();
    assert!(error.instance_of(LOGIC));
}

#[test]
fn testCanUseZeroForValue() {
    let v = value(Arguments {
        value: Some(Value::from("0")),
        ..Arguments::default()
    });
    assert!(v.identical(&Value::from("0")));
}

#[test]
fn testCanUseArrayForValue() {
    let v = value(Arguments {
        value: Some(Value::Array(php_array!["FOO" => "BAR"])),
        ..Arguments::default()
    });
    assert!(v.identical(&Value::Array(php_array!["FOO" => "BAR"])));
}

#[test]
fn testCanUseValueWithAtSign() {
    let v = value(Arguments {
        value: Some(Value::from("@service")),
        ..Arguments::default()
    });
    assert!(Reference::from_value(&v).is_some());
}

#[test]
fn testCanUseValueWithDoubleAtSign() {
    let v = value(Arguments {
        value: Some(Value::from("@@service")),
        ..Arguments::default()
    });
    assert!(v.identical(&Value::from("@service")));
}

#[test]
fn testCanUseValueWithAtAndEqualSign() {
    let v = value(Arguments {
        value: Some(Value::from("@=service")),
        ..Arguments::default()
    });
    assert!(Expression::of(&v).is_some());
}

#[test]
fn testCanUseEnv() {
    let v = value(Arguments {
        env: Some("SOME_ENV_VAR".into()),
        ..Arguments::default()
    });
    assert!(v.identical(&Value::from("%env(SOME_ENV_VAR)%")));
}

#[test]
fn testCanUseParam() {
    let v = value(Arguments {
        param: Some("some.param".into()),
        ..Arguments::default()
    });
    assert!(v.identical(&Value::from("%some.param%")));
}

#[rstest]
#[case::none(Arguments::default())]
#[case::value_and_service(Arguments { value: Some(Value::from("some-value")), service: Some("id".into()), ..Arguments::default() })]
#[case::value_service_expression(Arguments { value: Some(Value::from("some-value")), service: Some("id".into()), expression: Some("expr".into()), ..Arguments::default() })]
#[case::value_service_expression_env(Arguments { value: Some(Value::from("some-value")), service: Some("id".into()), expression: Some("expr".into()), env: Some("ENV".into()), ..Arguments::default() })]
#[case::all(Arguments { value: Some(Value::from("some-value")), service: Some("id".into()), expression: Some("expr".into()), env: Some("ENV".into()), param: Some("param".into()), ..Arguments::default() })]
fn testConstructThrowsOnMutuallyExclusiveOptions(#[case] arguments: Arguments) {
    let error = new(AUTOWIRE, arguments).unwrap_err();
    assert!(error.instance_of(LOGIC));
    assert_eq!(
        "#[Autowire] attribute must declare exactly one of $service, $expression, $env, $param or $value.",
        error.message()
    );
}
