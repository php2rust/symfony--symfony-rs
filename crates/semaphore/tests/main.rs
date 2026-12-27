//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod bundle;
mod key_test;
mod semaphore_factory_test;
mod semaphore_test;
mod serializer;
mod store;
mod support;
