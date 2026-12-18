//! The ported upstream tests (Tests/**/*Test.php), built as one binary:
//! one module per test class.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

#[path = "../../lock/tests/abstract_store_test_case.rs"]
mod abstract_store_test_case;
mod functional;
mod store;
