//! The ported tests of symfony/json-streamer, as one test binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod attribute;
mod bodies;
mod cache_warmer;
mod data_model;
mod declared;
#[cfg(feature = "dependency-injection")]
mod dependency_injection;
mod fixtures;
mod json_stream_reader_test;
mod json_stream_writer_test;
#[cfg(feature = "dependency-injection")]
mod json_streamer_bundle_test;
mod mapping;
mod read;
mod streamer_dumper_test;
mod support;
mod transformer;
mod value_transformer;
mod write;
