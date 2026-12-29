//! The integration tests, built as one binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod joli_notif_options_test;
mod joli_notif_transport_factory_test;
mod joli_notif_transport_test;
mod jolinotif;
mod sending_test;
