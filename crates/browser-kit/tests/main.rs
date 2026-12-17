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
mod support;
mod test_client;

use php_value::PhpArray;
use support::{assert_equals, assert_same, at, text};

/// `array_keys($array)`, as strings.
pub fn keys(array: &PhpArray) -> Vec<String> {
    array
        .keys()
        .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
        .collect()
}
