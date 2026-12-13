//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    non_snake_case,
    clippy::too_many_lines,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code ports PHPUnit tests (names, long tests, helpers that unwrap) as they are"
)]

mod attribute;
mod context;
mod declared;
mod dependency_injection;
mod encoder;
mod fixtures;
mod mapping;
mod name_converter;
mod normalizer;
mod php;
mod serializer_test;
