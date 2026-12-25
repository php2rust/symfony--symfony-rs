//! The integration tests, one binary (Cargo.toml `autotests = false`).
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code; a panic is a test failure"
)]

mod with_room_test;
