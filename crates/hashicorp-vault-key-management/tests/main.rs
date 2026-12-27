//! The tests of symfony/hashicorp-vault-key-management.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod kubernetes_auth_token_provider_test;
#[path = "../../key-management/tests/http_support.rs"]
#[expect(dead_code, reason = "each bridge uses a part")]
mod support;
mod transit_kms_factory_test;
mod transit_kms_integration_test;
mod transit_kms_test;
