//! The tests of symfony/json-path.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests fail by panicking"
)]

mod attribute;
mod functions;
mod json_crawler_test;
mod json_path_bundle_test;
mod json_path_compliance_test_suite_test;
mod json_path_pass_test;
mod json_path_test;
mod json_path_utils_test;
mod support;
mod test;
mod tokenizer;
