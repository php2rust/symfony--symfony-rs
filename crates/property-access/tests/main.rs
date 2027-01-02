//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared fixtures are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    non_snake_case,
    clippy::too_many_lines,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code ports PHPUnit tests (names, long tests, helpers that unwrap) as they are"
)]

mod array_access_cases;
#[cfg(feature = "dependency-injection")]
mod dependency_injection;
mod fixtures;
#[cfg(feature = "dependency-injection")]
mod property_access_bundle_test;
mod property_accessor;
mod property_accessor_array;
mod property_accessor_array_object;
mod property_accessor_builder;
mod property_accessor_non_traversable_array_object;
mod property_accessor_traversable_array_object;
mod property_accessor_wildcard;
mod property_path;
mod property_path_builder;
mod property_path_object;
#[cfg(feature = "dependency-injection")]
mod service_objects;
