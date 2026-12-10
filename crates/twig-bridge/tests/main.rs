//! The integration tests, built as one binary. Each `tests/*.rs` file is a
//! module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod app_variable_test;
mod handler_profiler_recorded;
mod http_foundation_extension_test;
mod http_kernel_extension_test;
mod routing_extension_test;
mod service_test;
mod translation_extension_recorded;
