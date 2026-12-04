//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod common;

mod application;
mod builtins;
mod command;
mod completion_input;
mod formatter;
mod github_action_reporter;
mod helper_set;
mod input_argument_option;
mod input_argv;
mod input_array;
mod input_definition;
mod output;
mod output_wrapper;
mod string_input;
mod strip_tags;
mod symfony_style;
mod table;
mod table_vectors;
