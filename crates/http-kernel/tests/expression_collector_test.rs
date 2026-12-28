//! Port of Symfony\Component\HttpKernel\Tests\CacheWarmer\ExpressionCollectorTest.php.
//!
//! Upstream: symfony/http-kernel Tests/CacheWarmer/ExpressionCollectorTest.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::cache_attribute;
use php2rs_rustfony_http_kernel::cache_warmer::expression_collector::{
    CollectedExpression, ExpressionCollector,
};
use php2rs_rustfony_http_kernel::map_payload_attribute::MapQueryString;
use symfony_expression_language::expression::Expression;

use crate::expression_controllers::{EXPRESSIONS_CONTROLLER, list, options, registry};

/// `new ExpressionCollector([ExpressionsController::class], $attributes)`.
fn collector(attributes: PhpArray) -> ExpressionCollector {
    ExpressionCollector::new(
        registry(),
        vec![EXPRESSIONS_CONTROLLER.to_owned()],
        attributes,
        PhpArray::new(),
    )
}

fn collected(
    expression: impl Into<Value>,
    variables: Option<&[&str]>,
    source: String,
) -> CollectedExpression {
    CollectedExpression {
        expression: expression.into(),
        variables: variables.map(|names| names.iter().map(|n| (*n).to_owned()).collect()),
        source,
    }
}

/// `assertEquals($expected, iterator_to_array($actual, false))`.
#[track_caller]
fn assert_collected(expected: &[CollectedExpression], actual: &[CollectedExpression]) {
    let same = expected.len() == actual.len()
        && expected.iter().zip(actual).all(|(expected, actual)| {
            loose_equals(&expected.expression, &actual.expression)
                && expected.variables == actual.variables
                && expected.source == actual.source
        });
    assert!(same, "{expected:?}\n{actual:?}");
}

#[test]
fn testGetAttributeExpressions() {
    let collector = collector(php_array![
        "cache" => php_array![cache_attribute::CLASS => php_array![
            "if" => options(true, Value::Null),
            "lastModified" => options(true, Value::Null),
            "etag" => options(true, list(&["args"])),
        ]],
        "query" => php_array![MapQueryString::CLASS => php_array![
            "validationGroups" => options(false, list(&["request", "args", "this"])),
        ]],
    ]);

    let controller = EXPRESSIONS_CONTROLLER;
    assert_collected(
        &[
            collected(
                "this.lastModified",
                None,
                format!("the \"lastModified\" option of #[Cache] on \"{controller}\""),
            ),
            collected(
                "request.isMethodSafe()",
                None,
                format!("the \"if\" option of #[Cache] on \"{controller}::show()\""),
            ),
            collected(
                Expression::object("args[\"id\"]"),
                Some(&["args"]),
                format!("the \"etag\" option of #[Cache] on \"{controller}::show()\""),
            ),
        ],
        &collector.get_attribute_expressions("cache"),
    );
    assert_collected(
        &[collected(
            Expression::object("\"Default\""),
            Some(&["request", "args", "this"]),
            format!(
                "the \"validationGroups\" option of #[MapQueryString] on the \"$query\" argument of \"{controller}::show()\""
            ),
        )],
        &collector.get_attribute_expressions("query"),
    );
    assert_collected(&[], &collector.get_attribute_expressions("other"));
}

#[test]
fn testStringsAreNotExpressionsUnlessDeclared() {
    let collector = collector(php_array![
        "cache" => php_array![cache_attribute::CLASS => php_array!["if" => options(false, Value::Null)]],
    ]);

    assert_collected(&[], &collector.get_attribute_expressions("cache"));
}

#[test]
fn testGetListedExpressions() {
    let collector = ExpressionCollector::new(
        registry(),
        Vec::new(),
        PhpArray::new(),
        php_array!["app" => php_array![
            "request.isSecure()" => options(list(&["request"]), list(&["the configuration", "the defaults"])),
            "1" => options(Value::Null, list(&[])),
        ]],
    );

    assert_collected(
        &[
            collected(
                "request.isSecure()",
                Some(&["request"]),
                "the configuration and the defaults".to_owned(),
            ),
            collected(
                "1",
                None,
                "the expressions listed for the \"app\" service".to_owned(),
            ),
        ],
        &collector.get_listed_expressions("app"),
    );
    assert_collected(&[], &collector.get_listed_expressions("other"));
}

#[test]
fn testGetErrorsReportsTheAttributesHoldingExpressionsThatCannotBeInstantiated() {
    let cache = collector(php_array![
        "cache" => php_array![cache_attribute::CLASS => php_array!["etag" => options(true, Value::Null)]],
    ]);
    cache.get_attribute_expressions("cache");

    let errors = cache.get_errors();
    assert_eq!(1, errors.len());
    assert_eq!(
        format!("#[Cache] on \"{EXPRESSIONS_CONTROLLER}::invalid()\""),
        errors[0].0
    );
    assert!(errors[0].1.message().contains("$maxage"));

    let query = collector(php_array![
        "query" => php_array![MapQueryString::CLASS => php_array![
            "validationGroups" => options(false, Value::Null),
        ]],
    ]);
    assert_eq!(0, query.get_errors().len());
}
