//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod common;

mod dependency_injection;

mod catalogue_message_catalogue_test;
mod merge_operation_test;
mod message_catalogue_test;
mod qt_file_loader_test;
mod recorded_catalogue;
mod recorded_qt;
mod recorded_xliff;
mod target_operation_test;
mod xliff_file_loader_test;
mod xliff_utils_test;
