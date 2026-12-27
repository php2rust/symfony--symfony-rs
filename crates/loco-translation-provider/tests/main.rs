//! The integration tests, built as one binary.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod loco_provider_factory_test;
mod loco_provider_factory_with_default_locale_test;
mod loco_provider_factory_without_translator_bag_test;
mod loco_provider_test;
mod loco_provider_with_default_locale_test;
mod loco_provider_without_translator_bag_test;
