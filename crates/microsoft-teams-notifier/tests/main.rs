//! The integration tests, built as one binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod action;
mod microsoft_teams_options_test;
mod microsoft_teams_transport_factory_test;
mod microsoft_teams_transport_test;
mod section;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `$array[$key]` (null when missing).
pub(crate) fn entry(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

/// `json_decode($json, true)`: an expected array written as JSON.
pub(crate) fn json(json: &str) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false).unwrap()
}

/// `$this->assertSame($expected, $actual)`.
#[track_caller]
pub(crate) fn assert_same(expected: &Value, actual: &Value) {
    assert!(expected.identical(actual), "{expected:?} !== {actual:?}");
}

/// `$this->assertCount($count, $array)`.
#[track_caller]
pub(crate) fn assert_count(count: usize, array: &Value) {
    let Value::Array(array) = array else {
        panic!("an array: {array:?}");
    };
    assert_eq!(count, array.len());
}
