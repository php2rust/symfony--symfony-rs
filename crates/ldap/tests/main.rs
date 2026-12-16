//! The upstream tests of symfony/ldap, as one test binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod adapter;
mod entry_test;
mod ldap_test;
mod security;
mod support;
