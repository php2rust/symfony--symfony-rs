//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

#[cfg(feature = "console")]
mod command;
#[cfg(feature = "dependency-injection")]
mod dependency_injection;
#[cfg(feature = "messenger")]
mod event_listener;
mod generator;
#[cfg(feature = "messenger")]
mod messenger;
#[cfg(all(feature = "dependency-injection", feature = "serializer"))]
mod normalizer_services_test;
mod recurring_message_test;
mod schedule_test;
#[cfg(feature = "dependency-injection")]
mod scheduler_bundle_test;
mod scheduler_test;
mod support;
mod trigger;
