//! The tests of symfony/azure-keyvault-key-management.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod azure_key_vault_algorithms_test;
mod azure_key_vault_factory_test;
mod azure_key_vault_test;
mod client_credentials_token_provider_test;
#[path = "../../key-management/tests/http_support.rs"]
#[expect(dead_code, reason = "each bridge uses a part")]
mod support;
