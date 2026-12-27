//! The tests of symfony/flysystem-key-management.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod dependency_injection;
mod flysystem_key_loader_test;
mod flysystem_kms_factory_test;
mod support;
