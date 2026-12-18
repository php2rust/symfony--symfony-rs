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

mod fake_chat_email_transport_test;
mod fake_chat_logger_transport_test;
mod fake_chat_transport_factory_test;
mod test_logger;
