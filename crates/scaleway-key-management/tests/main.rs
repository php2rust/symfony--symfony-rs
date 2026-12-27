//! The tests of symfony/scaleway-key-management.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod scaleway_kms_factory_test;
mod scaleway_kms_integration_test;
mod scaleway_kms_test;
#[path = "../../key-management/tests/http_support.rs"]
#[expect(dead_code, reason = "each bridge uses a part")]
mod support;
