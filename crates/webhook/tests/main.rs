//! The symfony/webhook tests, in one binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    reason = "a helper of the tests stops the test that calls it"
)]

#[cfg(feature = "dependency-injection")]
mod bundle;
mod client;
mod controller;
mod server;
mod signature_round_trip_test;
mod signatures;
mod test;
