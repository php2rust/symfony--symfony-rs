//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod cache_storage_test;
mod calendar_aligned_window_test;
mod compound_limiter_test;
mod compound_rate_limiter_factory_test;
mod fixed_window_limiter_test;
mod limiter_test;
mod lock;
mod no_limiter_test;
mod rate_limit_test;
mod rate_limiter_builder_test;
mod rate_limiter_factory_test;
mod rate_test;
mod sliding_window_limiter_test;
mod sliding_window_test;
mod support;
mod token_bucket_limiter_test;
mod token_bucket_test;
mod window_test;
