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

mod create_new_console_test;
mod executable_finder_test;
mod php_executable_finder_test;
mod process_failed_exception_test;
mod process_test;
mod process_windows_env_block_test;
mod run_process_message_handler_test;
mod support;
