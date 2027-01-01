//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::needless_pass_by_value,
    clippy::too_many_lines,
    non_snake_case,
    reason = "test code ports PHPUnit tests (names, long tests, helpers) as they are"
)]

mod edges;
mod object;
mod options_resolver;
mod options_resolver_introspector;
