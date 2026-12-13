//! `PhpFrameworkExtensionTest` and `YamlFrameworkExtensionTest`: the
//! tests of `FrameworkExtensionTestCase` on each loader's fixtures, built
//! as their own test binary (the recorded install is process-wide).
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod harness;
mod php_framework_extension_test;
mod test_case;
mod yaml_framework_extension_test;
