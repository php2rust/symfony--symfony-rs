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
mod command;
mod context;
mod data_collector;
mod debug;
mod declared;
mod dependency_injection;
mod depth_test;
mod deserialize_nested_array_of_objects_test;
mod encoder;
mod exception;
mod extractor;
mod fixtures;
mod mapping;
#[cfg(feature = "mime")]
mod mime_component;
mod name_converter;
mod normalizer;
mod php;
mod serializer_bundle_test;
mod serializer_cache_warmer_test;
mod serializer_test;
mod skip_invalid_attributes_test;
