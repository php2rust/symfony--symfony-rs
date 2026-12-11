//! Port of Symfony\Component\RateLimiter\RateLimiterFactoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter RateLimiterFactoryInterface.php

use std::sync::Arc;

use crate::exception::Error;
use crate::limiter_interface::LimiterInterface;

/// Creates limiters, one per key (an IP address, a user name, ...).
pub trait RateLimiterFactoryInterface: Send + Sync {
    /// `create($key = null)`.
    fn create(&self, key: Option<&str>) -> Result<Arc<dyn LimiterInterface>, Error>;
}
