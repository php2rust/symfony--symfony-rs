//! The functional tests: conversions both ways, and controllers of a
//! kernel that take and return PSR-7 messages.
//!
//! Upstream: none

#[cfg(feature = "http-kernel")]
mod controller_test;
mod covert_test;
