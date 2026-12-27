//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod class_exists_mock_test;
mod clock_mock_test;
#[cfg(feature = "error-handler")]
mod debug_class_loader_issue_trigger_resolver_test;
mod deprecation_error_handler;
mod dns_mock_test;
mod enum_exists_mock_test;
#[cfg(feature = "http-client")]
mod extension;
#[cfg(feature = "http-client")]
mod http_recorder_test;
#[cfg(feature = "http-client")]
mod httprecorder_test;
