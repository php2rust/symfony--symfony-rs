//! Port of Symfony\Component\RateLimiter\CompoundRateLimiterFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter CompoundRateLimiterFactory.php

use std::sync::Arc;

use crate::compound_limiter::CompoundLimiter;
use crate::exception::Error;
use crate::limiter_interface::LimiterInterface;
use crate::rate_limiter_factory_interface::RateLimiterFactoryInterface;

/// Creates a `CompoundLimiter` of the limiters of several factories.
pub struct CompoundRateLimiterFactory {
    rate_limiter_factories: Vec<Arc<dyn RateLimiterFactoryInterface>>,
}

impl std::fmt::Debug for CompoundRateLimiterFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompoundRateLimiterFactory")
            .field("factories", &self.rate_limiter_factories.len())
            .finish()
    }
}

impl CompoundRateLimiterFactory {
    pub fn new(rate_limiter_factories: Vec<Arc<dyn RateLimiterFactoryInterface>>) -> Self {
        Self {
            rate_limiter_factories,
        }
    }
}

impl RateLimiterFactoryInterface for CompoundRateLimiterFactory {
    fn create(&self, key: Option<&str>) -> Result<Arc<dyn LimiterInterface>, Error> {
        let mut rate_limiters = Vec::new();

        for rate_limiter_factory in &self.rate_limiter_factories {
            rate_limiters.push(rate_limiter_factory.create(key)?);
        }

        Ok(Arc::new(CompoundLimiter::new(rate_limiters)?))
    }
}
