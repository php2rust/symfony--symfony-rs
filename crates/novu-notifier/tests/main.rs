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

mod novu_options_test;
mod novu_subscriber_recipient_test;
mod novu_transport_factory_test;
mod novu_transport_test;
