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

#[cfg(feature = "dependency-injection")]
mod dependency_injection;
mod middleware;
mod support;
mod transport;
