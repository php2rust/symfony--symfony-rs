//! The assertion helpers the browser tests share. The
//! symfony-browser-kit-http-browser tests mount this file too, for the
//! `AbstractBrowserTest` tests that `HttpBrowserTest` inherits.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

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
        php2rs_compatibility_tools::value::vectors::phpunit_equals(
            &Value::Array(expected.clone()),
            &Value::Array(actual.clone())
        ),
        "expected {expected:?}, got {actual:?}"
    );
}
