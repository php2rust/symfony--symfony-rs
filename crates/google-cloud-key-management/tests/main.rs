//! The tests of symfony/google-cloud-key-management.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod google_cloud_kms_factory_test;
mod google_cloud_kms_integrity_test;
mod google_cloud_kms_test;
mod service_account_token_provider_test;
#[path = "../../key-management/tests/http_support.rs"]
#[expect(dead_code, reason = "each bridge uses a part")]
mod support;
