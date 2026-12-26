//! The ported tests of symfony/object-mapper.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::similar_names,
    non_snake_case,
    reason = "test code: PHPUnit's test and variable names, and a panic is a test failure"
)]

mod bodies;
mod declared;
#[cfg(feature = "dependency-injection")]
mod dependency_injection;
mod metadata;
mod object_mapper_test;
mod object_mapper_with_enum_test;
mod object_mapper_with_property_accessor_test;
