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

mod add_console_command_pass;
mod add_console_command_pass_services;
mod application_container;
mod argument_locators_vectors;
mod console_argument_value_resolver_pass;
mod console_bundle_test;
mod console_bundle_vectors;
mod console_events_test;
mod container_command_loader;
mod di_passes_vectors;
mod register_command_argument_locators_pass;
mod remove_empty_command_argument_locators_pass;
