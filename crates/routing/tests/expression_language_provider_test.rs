//! Port of Symfony\Component\Routing\Tests\Matcher\ExpressionLanguageProviderTest.php.
//! The functions are closures that return closures, as upstream's
//! `ServiceLocator` holds them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Tests/Matcher/ExpressionLanguageProviderTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php_value::object::Closure;
use php_value::{PhpArray, Thrown, Value};
use rstest::{fixture, rstest};
use symfony_dependency_injection::service_locator::{LocatorEntry, ServiceLocator};
use symfony_expression_language::ExpressionLanguage;
use symfony_routing::expression_language_provider::ExpressionLanguageProvider;
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct SetUp {
    context: RequestContext,
    expression_language: ExpressionLanguage,
}

/// A service of the locator: `static fn () => $function`.
fn entry(name: &str, function: fn(&[Value]) -> Value) -> (String, LocatorEntry) {
    (
        name.to_owned(),
        LocatorEntry::new(move |_| Ok(Closure::object(function))),
    )
}

#[fixture]
fn set_up() -> SetUp {
    let function_provider = Arc::new(ServiceLocator::new(vec![
        entry("env", |args| {
            match args
                .first()
                .and_then(Value::to_php_string)
                .as_ref()
                .map(php_value::PhpString::as_bytes)
            {
                Some(b"APP_ENV") => Value::from("test"),
                Some(b"PHP_VERSION") => Value::from("7.2"),
                _ => Value::Null,
            }
        }),
        entry("sum", |args| match (args.first(), args.get(1)) {
            (Some(Value::Int(a)), Some(Value::Int(b))) => Value::Int(a + b),
            _ => Value::Null,
        }),
        entry("foo", |_| Value::from("bar")),
        (
            "fail".to_owned(),
            LocatorEntry::new(|_| {
                Ok(Closure::throwing_object(|_| {
                    Err(Thrown::new("DomainException", "from the function", 0))
                }))
            }),
        ),
    ]));

    let mut context = RequestContext::default();
    context.set_parameter(b"_functions", Value::Object(function_provider.clone()));

    let mut expression_language = ExpressionLanguage::new();
    expression_language
        .register_provider(&ExpressionLanguageProvider::new(function_provider))
        .unwrap();
    SetUp {
        context,
        expression_language,
    }
}

#[rstest]
#[case::env(
    "env(\"APP_ENV\")",
    "($context->getParameter('_functions')->get('env')(\"APP_ENV\"))"
)]
#[case::sum(
    "sum(1, 2)",
    "($context->getParameter('_functions')->get('sum')(1, 2))"
)]
#[case::foo("foo()", "($context->getParameter('_functions')->get('foo')())")]
fn testCompile(set_up: SetUp, #[case] expression: &str, #[case] expected: &str) -> TestResult {
    let compiled = set_up
        .expression_language
        .compile(expression, &PhpArray::new())?;
    assert_eq!(expected.as_bytes(), compiled.as_bytes());
    Ok(())
}

#[rstest]
#[case::app_env("env(\"APP_ENV\")", Value::from("test"))]
#[case::php_version("env(\"PHP_VERSION\")", Value::from("7.2"))]
#[case::unknown("env(\"unknown_env_variable\")", Value::Null)]
#[case::sum("sum(1, 2)", Value::Int(3))]
#[case::foo("foo()", Value::from("bar"))]
fn testEvaluate(set_up: SetUp, #[case] expression: &str, #[case] expected: Value) -> TestResult {
    let mut values = PhpArray::new();
    values.insert("context", RequestContextObject::value(set_up.context));
    assert_eq!(
        expected,
        set_up.expression_language.evaluate(expression, &values)?
    );
    Ok(())
}

/// Not an upstream test.
#[rstest]
fn what_a_function_throws_is_passed_on(set_up: SetUp) {
    let mut values = PhpArray::new();
    values.insert("context", RequestContextObject::value(set_up.context));

    let error = set_up
        .expression_language
        .evaluate("fail()", &values)
        .unwrap_err();

    assert_eq!("DomainException", error.class().name());
    assert_eq!(b"from the function".as_slice(), error.message().as_bytes());
}
