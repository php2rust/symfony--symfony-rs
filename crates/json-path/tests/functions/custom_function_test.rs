//! Port of upstream's `CustomFunctionTest`: each test replays the crawls PHP
//! made when running it (see `support.rs`), with the test's functions
//! written in Rust.
//!
//! Upstream: symfony/json-path Tests/Functions/CustomFunctionTest.php

use crate::support::{
    Context, concat, double, exists, failing, functions, is_positive, length, nodes_of_non_null,
    nodes_of_value, replay, stringify, surround, upper,
};

#[test]
fn test_custom_function_with_single_argument() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionWithSingleArgument",
        &Context {
            functions: functions([("upper", upper())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_with_multiple_arguments() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionWithMultipleArguments",
        &Context {
            functions: functions([("concat", concat())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_with_multiple_arguments_as_function_argument() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionWithMultipleArgumentsAsFunctionArgument",
        &Context {
            functions: functions([("concat", concat())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_boolean_function() {
    replay(
        "CustomFunctionTest",
        "testBooleanFunction",
        &Context {
            functions: functions([("is_positive", is_positive())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_numeric_function() {
    replay(
        "CustomFunctionTest",
        "testNumericFunction",
        &Context {
            functions: functions([("double", double())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_receives_evaluated_arguments() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionReceivesEvaluatedArguments",
        &Context {
            functions: functions([("surround", surround())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_throwing_exception_is_wrapped() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionThrowingExceptionIsWrapped",
        &Context {
            functions: functions([("failing", failing())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_overrides_built_in() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionOverridesBuiltIn",
        &Context {
            functions: functions([("length", length())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_arity_validation() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionArityValidation",
        &Context {
            functions: functions([("concat", concat())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_logical_return_type_cannot_be_compared() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionLogicalReturnTypeCannotBeCompared",
        &Context {
            functions: functions([("exists", exists())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_logical_return_type_can_be_used_as_filter() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionLogicalReturnTypeCanBeUsedAsFilter",
        &Context {
            functions: functions([("exists", exists())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_value_return_type_cannot_be_used_as_filter() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionValueReturnTypeCannotBeUsedAsFilter",
        &Context {
            functions: functions([("stringify", stringify())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_nodes_return_type_cannot_be_compared() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionNodesReturnTypeCannotBeCompared",
        &Context {
            functions: functions([("nodes", nodes_of_value())]),
            ..Context::default()
        },
    );
}

#[test]
fn test_custom_function_nodes_return_type_can_be_used_as_filter() {
    replay(
        "CustomFunctionTest",
        "testCustomFunctionNodesReturnTypeCanBeUsedAsFilter",
        &Context {
            functions: functions([("nodes", nodes_of_non_null())]),
            ..Context::default()
        },
    );
}
