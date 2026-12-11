//! The `Policy` namespace.
//!
//! Upstream: none

pub mod calendar_aligned_window;
pub mod fixed_window_limiter;
pub mod no_limiter;
pub mod rate;
mod reset_limiter_trait;
pub mod sliding_window;
pub mod sliding_window_limiter;
pub mod token_bucket;
pub mod token_bucket_limiter;
pub mod window;
