//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod abstract_browser_test;
mod browser_cookie_value_same_test;
mod browser_has_cookie_test;
mod cookie_date_test;
mod cookie_jar_test;
mod cookie_test;
mod history_test;
mod request_test;
mod response_test;
mod test_client;

use php_value::{Key, PhpArray, Value};

/// `$array[$key]`, `null` when missing.
pub fn at<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    array.get(&Key::from(key)).unwrap_or(&NULL)
}

/// `$value` as a string, for `assertSame('...', $value)` on strings.
pub fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
        _ => None,
    }
}

/// `array_keys($array)`, as strings.
pub fn keys(array: &PhpArray) -> Vec<String> {
    array
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect()
}

/// `assertSame($expected, $actual)` on arrays.
///
/// # Panics
///
/// When they differ.
#[track_caller]
pub fn assert_same(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        Value::Array(expected.clone()).identical(&Value::Array(actual.clone())),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `assertEquals($expected, $actual)` on arrays.
///
/// # Panics
///
/// When they differ.
#[track_caller]
pub fn assert_equals(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        php_value::vectors::phpunit_equals(
            &Value::Array(expected.clone()),
            &Value::Array(actual.clone())
        ),
        "expected {expected:?}, got {actual:?}"
    );
}
