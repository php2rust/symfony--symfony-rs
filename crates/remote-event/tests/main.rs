//! The symfony/remote-event tests, in one binary.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod event;
mod messenger;
mod remote_event_bundle_test;
