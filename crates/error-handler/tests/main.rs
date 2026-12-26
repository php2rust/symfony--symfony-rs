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

mod class_loader_test;
mod class_not_found_error_enhancer_test;
mod cli_dumper_file_link_format_test;
mod cli_error_renderer_test;
mod debug_class_loader_test;
mod error_dump_command_test;
mod error_handler_test;
mod fatal_error_test;
mod file_link_formatter_test;
mod fixtures;
mod flatten_exception_test;
mod html_error_renderer_test;
mod html_renderer_recorded;
mod logs_view_test;
mod php_declarations;
mod undefined_function_error_enhancer_test;
mod undefined_method_error_enhancer_test;
