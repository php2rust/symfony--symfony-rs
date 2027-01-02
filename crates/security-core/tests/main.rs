//! Tests of symfony-security-core: the upstream tests, ported. One binary;
//! each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod access_decision_manager_test;
mod application_user_test;
mod authenticated_voter_test;
mod authentication_trust_resolver_test;
mod authorization_checker_test;
mod chain_user_provider_test;
mod common;
#[cfg(all(feature = "expression-language", feature = "http-foundation"))]
mod expression_language_provider_test;
#[cfg(feature = "expression-language")]
mod expression_language_test;
#[cfg(feature = "expression-language")]
mod expression_voter_test;
mod mermaid_dumper_test;
mod mocks;
mod oauth2_user_test;
#[cfg(feature = "string")]
mod object_token_test;
mod oidc_user_provider_test;
mod oidc_user_test;
#[cfg(feature = "cache")]
mod remember_me_test;
mod resources;
#[cfg(feature = "signature")]
mod signature_test;
#[cfg(feature = "signature")]
mod signature_vectors_test;
mod token_test;
mod traceable_access_decision_manager_test;
#[cfg(feature = "event-dispatcher")]
mod traceable_voter_test;
mod unserialize_trampoline_test;
#[cfg(feature = "http-foundation")]
mod usage_tracking_token_storage_test;
mod user_test;
#[cfg(feature = "validator")]
mod validator;
mod voter_test;
