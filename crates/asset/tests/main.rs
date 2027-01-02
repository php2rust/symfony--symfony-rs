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

mod asset_bundle_test;
mod common;

mod empty_version_strategy_test;
mod json_manifest_version_strategy_test;
mod null_context_test;
mod objects_recorded;
mod package_test;
mod packages_test;
mod path_package_test;
mod request_stack_context_test;
mod static_version_strategy_test;
mod url_package_test;
