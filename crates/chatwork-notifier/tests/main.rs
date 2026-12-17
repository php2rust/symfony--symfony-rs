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

mod chatwork_message_body_builder_test;
mod chatwork_options_test;
mod chatwork_transport_factory_test;
mod chatwork_transport_test;
