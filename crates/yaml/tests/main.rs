//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod common;

mod advisories;
mod dumper_test;
mod escaping;
mod file_header_schema_resolver;
mod inline_test;
mod lint_command;
mod lint_command_vectors;
mod parse_exception;
mod parser_test;
mod schema_validator;
mod timestamps;
mod yaml_test;
mod yaml_test_suite_test;
