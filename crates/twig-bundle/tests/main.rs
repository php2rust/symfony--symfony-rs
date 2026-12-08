//! The integration tests, built as one binary. Each `tests/*.rs` file is a
//! module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

// The recorders' dump of a container, shared with symfony-framework-bundle's
// tests: the same recorder makes both crates' vectors.
#[path = "../../framework-bundle/tests/dump.rs"]
mod dump;
mod service_files_recorded;
