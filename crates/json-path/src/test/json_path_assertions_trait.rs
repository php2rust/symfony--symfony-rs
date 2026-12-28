//! `Test\\JsonPathAssertionsTrait`: `Assert::assertThat()` with the
//! JSON path constraints.
//!
//! Upstream: symfony/json-path Test/JsonPathAssertionsTrait.php

use std::fmt;
use std::fmt::Write as _;

use php2rs_compatibility_tools::value::Value;

use super::Constraint;
use super::json_path_contains::JsonPathContains;
use super::json_path_count::JsonPathCount;
use super::json_path_equals::JsonPathEquals;
use super::json_path_not_contains::JsonPathNotContains;
use super::json_path_not_equals::JsonPathNotEquals;
use super::json_path_not_same::JsonPathNotSame;
use super::json_path_same::JsonPathSame;
use crate::json_path::JsonPath;

/// `PHPUnit\Framework\AssertionFailedError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssertionFailedError {
    message: String,
}

impl AssertionFailedError {
    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for AssertionFailedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AssertionFailedError {}

/// The result of an assertion.
pub type AssertionResult = Result<(), AssertionFailedError>;

/// `Assert::assertThat($value, $constraint, $message)`.
fn assert_that(value: &Value, constraint: &impl Constraint, message: &str) -> AssertionResult {
    if constraint.matches(value) {
        return Ok(());
    }

    let mut text = String::new();
    if !message.is_empty() {
        text.push_str(message);
        text.push('\n');
    }
    let _ = write!(
        text,
        "Failed asserting that {} {}.",
        export(value),
        constraint.to_string()
    );

    Err(AssertionFailedError { message: text })
}

/// What PHPUnit's exporter shows of a value.
fn export(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => php2rs_compatibility_tools::value::numeric::var_export_float(*f),
        Value::String(s) => format!("'{}'", String::from_utf8_lossy(s.as_bytes())),
        Value::Array(array) => {
            let entries: Vec<String> = array
                .iter()
                .map(|(key, value)| {
                    format!(
                        "    {} => {}",
                        export(&Value::from(key.clone())),
                        export(value)
                    )
                })
                .collect();
            format!("Array &0 [\n{}\n]", entries.join(",\n"))
        }
        other => format!("{other:?}"),
    }
}

/// `assertJsonPathEquals($expectedValue, $jsonPath, $json, $message)`.
///
/// # Errors
///
/// The failed assertion.
pub fn assert_json_path_equals(
    expected_value: &Value,
    json_path: impl Into<JsonPath>,
    json: &str,
    message: &str,
) -> AssertionResult {
    assert_that(
        expected_value,
        &JsonPathEquals::new(json_path, json),
        message,
    )
}

/// `assertJsonPathNotEquals($expectedValue, $jsonPath, $json, $message)`.
///
/// # Errors
///
/// The failed assertion.
pub fn assert_json_path_not_equals(
    expected_value: &Value,
    json_path: impl Into<JsonPath>,
    json: &str,
    message: &str,
) -> AssertionResult {
    assert_that(
        expected_value,
        &JsonPathNotEquals::new(json_path, json),
        message,
    )
}

/// `assertJsonPathCount($expectedCount, $jsonPath, $json, $message)`.
///
/// # Errors
///
/// The failed assertion.
pub fn assert_json_path_count(
    expected_count: i64,
    json_path: impl Into<JsonPath>,
    json: &str,
    message: &str,
) -> AssertionResult {
    assert_that(
        &Value::Int(expected_count),
        &JsonPathCount::new(json_path, json),
        message,
    )
}

/// `assertJsonPathSame($expectedValue, $jsonPath, $json, $message)`.
///
/// # Errors
///
/// The failed assertion.
pub fn assert_json_path_same(
    expected_value: &Value,
    json_path: impl Into<JsonPath>,
    json: &str,
    message: &str,
) -> AssertionResult {
    assert_that(expected_value, &JsonPathSame::new(json_path, json), message)
}

/// `assertJsonPathNotSame($expectedValue, $jsonPath, $json, $message)`.
///
/// # Errors
///
/// The failed assertion.
pub fn assert_json_path_not_same(
    expected_value: &Value,
    json_path: impl Into<JsonPath>,
    json: &str,
    message: &str,
) -> AssertionResult {
    assert_that(
        expected_value,
        &JsonPathNotSame::new(json_path, json),
        message,
    )
}

/// `assertJsonPathContains($expectedValue, $jsonPath, $json, $strict, $message)`.
///
/// # Errors
///
/// The failed assertion.
pub fn assert_json_path_contains(
    expected_value: &Value,
    json_path: impl Into<JsonPath>,
    json: &str,
    strict: bool,
    message: &str,
) -> AssertionResult {
    assert_that(
        expected_value,
        &JsonPathContains::new(json_path, json, strict),
        message,
    )
}

/// `assertJsonPathNotContains($expectedValue, $jsonPath, $json, $strict, $message)`.
///
/// # Errors
///
/// The failed assertion.
pub fn assert_json_path_not_contains(
    expected_value: &Value,
    json_path: impl Into<JsonPath>,
    json: &str,
    strict: bool,
    message: &str,
) -> AssertionResult {
    assert_that(
        expected_value,
        &JsonPathNotContains::new(json_path, json, strict),
        message,
    )
}
