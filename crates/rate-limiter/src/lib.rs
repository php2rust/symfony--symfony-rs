//! Port of the symfony/rate-limiter component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod compound_limiter;
pub mod compound_rate_limiter_factory;
pub mod event;
pub mod exception;
pub mod limiter_interface;
pub mod lock;
pub mod php;
pub mod policy;
pub mod rate_limit;
pub mod rate_limiter_builder;
pub mod rate_limiter_factory;
pub mod rate_limiter_factory_interface;
pub mod reservation;
pub mod service_object;
pub mod state_classes;
pub mod storage;
pub mod util;

pub use compound_limiter::CompoundLimiter;
pub use compound_rate_limiter_factory::CompoundRateLimiterFactory;
pub use event::rate_limit_exceeded_event::RateLimitExceededEvent;
pub use exception::Error;
pub use limiter_interface::{LimiterInterface, LimiterStateInterface, State};
pub use lock::{LimiterLock, LimiterLockFactory, LockError};
pub use rate_limit::RateLimit;
pub use rate_limiter_builder::{AnchorAt, Interval, RateLimiterBuilder};
pub use rate_limiter_factory::RateLimiterFactory;
pub use rate_limiter_factory_interface::RateLimiterFactoryInterface;
pub use reservation::Reservation;
