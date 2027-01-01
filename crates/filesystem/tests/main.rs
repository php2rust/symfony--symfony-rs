//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]
#![allow(clippy::unwrap_used, reason = "tests")]

mod exception_test;
mod filesystem_test;
mod objects_by_name;
mod path_test;
