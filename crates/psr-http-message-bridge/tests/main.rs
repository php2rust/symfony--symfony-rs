//! The integration tests, built as one binary. Each `tests/*.rs` file is a
//! module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "test code: a panic is a test failure"
)]

#[cfg(feature = "http-kernel")]
mod argument_value_resolver;
#[cfg(feature = "http-kernel")]
mod event_listener;
mod factory;
mod fixtures;
mod functional;
mod message_object;
mod support;
