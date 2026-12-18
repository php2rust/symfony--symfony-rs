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

mod discord_bot_transport_test;
mod discord_options_test;
mod discord_transport_factory_test;
mod discord_transport_test;
mod embeds;
