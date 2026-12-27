//! The ported tests of symfony/json-schema, as one test binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]
#![cfg(all(feature = "serializer", feature = "validator"))]

mod class_schema_resolver;
mod configuration_test;
mod definition_policy;
mod dialect_keywords_test;
mod dialect_test;
mod extensions;
mod fixtures;
mod generic_schema_generator_test;
#[cfg(feature = "dependency-injection")]
mod json_schema_bundle_test;
mod schema_document_test;
mod schema_generator_test;
mod schema_test;
mod support;
