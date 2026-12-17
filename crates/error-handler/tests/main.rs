//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod cli_dumper_file_link_format_test;
mod file_link_formatter_test;
mod flatten_exception_test;
mod html_error_renderer_test;
mod html_renderer_recorded;
