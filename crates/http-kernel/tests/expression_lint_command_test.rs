//! Port of Symfony\Component\HttpKernel\Tests\Command\ExpressionLintCommandTest.php.
//!
//! Upstream: symfony/http-kernel Tests/Command/ExpressionLintCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::cache_attribute;
use php2rs_rustfony_http_kernel::cache_warmer::expression_collector::ExpressionCollector;
use php2rs_rustfony_http_kernel::expression_lint_command::ExpressionLintCommand;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_expression_language::expression_language::ExpressionLanguage;

use crate::expression_controllers::{
    INVALID_EXPRESSIONS_CONTROLLER, LINT_EXPRESSIONS_CONTROLLER, list, options, registry,
};

/// Runs `new ExpressionLintCommand(['app' => new ExpressionLanguage()], new
/// ExpressionCollector($controllers, $attributes, $expressions))`: its
/// status, and its display with one space for several.
fn run(
    controllers: &[&str],
    attributes: PhpArray,
    expressions: PhpArray,
    decorated: Option<bool>,
) -> (i64, String) {
    let app = |array: PhpArray| {
        if array.is_empty() {
            array
        } else {
            php_array!["app" => array]
        }
    };
    let collector = ExpressionCollector::new(
        registry(),
        controllers.iter().map(|c| (*c).to_owned()).collect(),
        app(attributes),
        app(expressions),
    );
    let command = ExpressionLintCommand::command(
        vec![("app".to_owned(), Arc::new(ExpressionLanguage::new()))],
        Arc::new(collector),
    )
    .unwrap();
    let mut tester = CommandTester::new(command);
    let status = tester
        .execute(
            PhpArray::new(),
            ExecuteOptions {
                decorated,
                ..ExecuteOptions::default()
            },
        )
        .unwrap();
    let display = tester.get_display(true).unwrap();
    let words: Vec<&str> = display.split(' ').filter(|word| !word.is_empty()).collect();
    (status, words.join(" "))
}

#[track_caller]
fn assert_contains(needle: &str, display: &str) {
    assert!(display.contains(needle), "{needle}\n{display}");
}

#[test]
fn testValidExpressions() {
    let (status, display) = run(
        &[],
        PhpArray::new(),
        php_array![
            "a + 1" => options(list(&["a"]), list(&["the configuration"])),
            "b + 1" => options(Value::Null, list(&[])),
        ],
        None,
    );

    assert_eq!(0, status);
    assert_contains("All 2 expressions are valid.", &display);
}

#[test]
fn testValidAttributeExpressions() {
    let variables = || list(&["request", "args", "this"]);
    let (status, display) = run(
        &[LINT_EXPRESSIONS_CONTROLLER],
        php_array![cache_attribute::CLASS => php_array![
            "if" => options(true, variables()),
            "etag" => options(true, variables()),
        ]],
        PhpArray::new(),
        None,
    );

    assert_eq!(0, status);
    assert_contains("All 2 expressions are valid.", &display);
}

#[test]
fn testInvalidExpressions() {
    let (status, display) = run(
        &[INVALID_EXPRESSIONS_CONTROLLER],
        php_array![cache_attribute::CLASS => php_array![
            "if" => options(true, Value::Null),
            "etag" => options(true, list(&["request", "args", "this"])),
        ]],
        php_array![
            "a + 1" => options(list(&["b"]), list(&["the configuration", "another place"])),
            "a +" => options(Value::Null, list(&[])),
            "unknown()" => options(Value::Null, list(&["the configuration"])),
        ],
        None,
    );

    assert_eq!(1, status);
    let controller = INVALID_EXPRESSIONS_CONTROLLER;
    for needle in [
        &format!("ERROR in the \"if\" option of #[Cache] on \"{controller}::invalid()\""),
        ">> Unexpected token \"name\" of value \"and\" around position 12 for expression `this.ready and`.",
        &format!("ERROR in the \"etag\" option of #[Cache] on \"{controller}::invalid()\""),
        ">> Variable \"id\" is not valid around position 1 for expression `id`.",
        "ERROR in the configuration and another place",
        ">> Variable \"a\" is not valid around position 1 for expression `a + 1`.",
        "ERROR in the expressions listed for the \"app\" service",
        ">> The function \"unknown\" does not exist",
        &format!("ERROR in #[Cache] on \"{controller}::broken()\""),
        "$maxage",
        "Found 6 errors while linting 5 expressions.",
    ] {
        assert_contains(needle, &display);
    }
}

#[test]
fn testInvalidExpressionsWithMarkup() {
    let (status, display) = run(
        &[],
        PhpArray::new(),
        php_array![
            "foo(\"</info>x\")" => options(Value::Null, list(&["the <comment>configuration</comment>"])),
        ],
        Some(false),
    );

    assert_eq!(1, status);
    assert_contains("ERROR in the <comment>configuration</comment>", &display);
    assert_contains(
        ">> The function \"foo\" does not exist around position 1 for expression `foo(\"</info>x\")`.",
        &display,
    );
}
