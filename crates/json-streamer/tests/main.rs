//! The ported tests of symfony/json-streamer, as one test binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod read;
mod support;
mod transformer;
mod value_transformer;
