//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod common;

mod abstract_property_info_extractor_test;
mod cache_warmer;
mod class_keywords_resolution_test;
mod constructor_extractor_test;
mod dependency_injection;
mod doc_block_extractor_object_test;
mod extractor_service_test;
mod php_doc_extractor_test;
mod php_stan_extractor_test;
mod property_info_bundle_test;
mod property_info_cache_extractor_test;
mod property_info_constructor_pass_test;
mod property_info_pass_test;
mod reflection_extractor_test;
mod remove_property_info_cache_pass_test;
mod serializer_extractor_test;
mod with_accessors_test;
