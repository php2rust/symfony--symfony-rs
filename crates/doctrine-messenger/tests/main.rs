//! The integration tests, as one binary.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the tests keep upstream's method names")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code"
)]

mod event_listener;
mod inbox;
mod support;
mod transport;
