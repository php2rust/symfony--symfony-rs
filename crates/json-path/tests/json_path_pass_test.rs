//! Port of JsonPathPassTest.php.
//!
//! Upstream: symfony/json-path Tests/DependencyInjection/JsonPathPassTest.php

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_json_path::FunctionReturnType;
use php2rs_rustfony_json_path::bundle::json_path_pass::{JsonPathPass, case_value};
use php2rs_rustfony_json_path::bundle::services::JSON_PATH_CRAWLER;
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface as _;

/// Argument 1 of the crawler after the pass, with a function service
/// `upper` that has the tag `json_path.function` with `tag`.
fn process(tag: PhpArray) -> Value {
    let mut container = ContainerBuilder::new();
    container
        .register("json_path.crawler", Some(JSON_PATH_CRAWLER))
        .unwrap()
        .set_arguments(php_array![Value::Null, PhpArray::new()]);
    container
        .register("upper", None)
        .unwrap()
        .add_tag("json_path.function", tag);

    JsonPathPass.process(&mut container).unwrap();

    container
        .get_definition("json_path.crawler")
        .unwrap()
        .argument(1)
        .unwrap()
}

fn metadata(return_type: Value) -> Value {
    Value::Array(php_array![
        "upper" => php_array!["arity" => 1, "return_type" => return_type],
    ])
}

#[test]
fn testReturnTypeIsReadBackFromTheTag() {
    assert_eq!(
        metadata(case_value(FunctionReturnType::Logical)),
        process(php_array!["name" => "upper", "return_type" => "logical", "arity" => 1])
    );
}

#[test]
fn testReturnTypeIsKeptWhenTheTagAlreadyHoldsAnEnum() {
    let nodes = case_value(FunctionReturnType::Nodes);
    assert_eq!(
        metadata(nodes.clone()),
        process(php_array!["name" => "upper", "return_type" => nodes, "arity" => 1])
    );
}

#[test]
fn testReturnTypeDefaultsToNull() {
    assert_eq!(
        metadata(Value::Null),
        process(php_array!["name" => "upper", "arity" => 1])
    );
}
