//! The tests of symfony/doctrine-orm-key-management.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod automatic_encrypted_column_test;
mod dependency_injection;
mod encrypted_column_test;
mod event_listener;
mod schema_listener;
mod support;
