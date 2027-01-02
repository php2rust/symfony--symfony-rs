//! The integration tests, built as one binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod constraint_test;
mod crawler_test;
mod encodings_recorded;
mod field_test;
mod form_test;
mod html5_recorded;
mod link_image_test;
