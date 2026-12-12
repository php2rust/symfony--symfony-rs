//! Tests of symfony-security-http: the upstream tests, ported. One binary;
//! each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod common;
mod context_listener_test;
mod firewall_test;
mod fixtures;
mod is_granted_attribute_listener_test;
mod user_value_resolver_test;
