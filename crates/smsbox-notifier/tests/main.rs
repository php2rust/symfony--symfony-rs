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

mod r#enum;
mod smsbox_options_test;
mod smsbox_transport_factory_test;
mod smsbox_transport_test;
mod webhook;
