//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod command;
mod factory;
mod ulid_test;
mod uuid47_transformer_test;
mod uuid_test;
