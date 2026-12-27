//! symfony/rate-limiter's `RateLimiterBundle` and `DefaultLockFactoryPass`,
//! and the constructors of the component's services.
//!
//! It is a crate of its own, not a feature of symfony-rate-limiter as
//! upstream ships it: the services hold locks and cache pools, and the
//! ports of symfony/lock and symfony/cache depend on symfony-rate-limiter
//! (the lock has its `LimiterLockFactory`), and Cargo refuses that cycle
//! even through optional dependencies.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod bundle;
mod default_lock_factory_pass;
pub mod services;

pub use bundle::{RATE_LIMITER_BUNDLE, RateLimiterBundle};
pub use default_lock_factory_pass::DefaultLockFactoryPass;
