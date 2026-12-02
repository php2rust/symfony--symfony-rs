//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "test code; a panic is a test failure")]

mod clock;
mod clock_aware_trait;
mod clock_before_class;
mod date_point;
mod mock_clock;
mod monotonic_clock;
mod native_clock;
mod php;
