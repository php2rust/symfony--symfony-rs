//! The html-sanitizer integration tests, one binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod bundle;
mod html_sanitizer_all_test;
mod html_sanitizer_config_test;
mod html_sanitizer_custom_test;
mod native_parser_test;
mod node_test;
mod string_sanitizer_test;
mod url_sanitizer_test;
mod w3c_reference_test;
