//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "test code; a panic is a test failure")]

mod command_vectors;
mod debug_command;
mod dotenv_dump_command;
mod dotenv_test;
mod parse;
