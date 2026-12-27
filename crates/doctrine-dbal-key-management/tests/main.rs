//! The tests of symfony/doctrine-dbal-key-management.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod data_key_store_test;
mod encrypted_type_test;
mod support;
