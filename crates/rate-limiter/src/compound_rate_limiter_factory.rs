//! Port of Symfony\Component\RateLimiter\CompoundRateLimiterFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter CompoundRateLimiterFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Key;

use crate::compound_limiter::CompoundLimiter;
use crate::exception::Error;
use crate::limiter_interface::LimiterInterface;
use crate::rate_limiter_factory_interface::RateLimiterFactoryInterface;

/// Creates a `CompoundLimiter` of the limiters of several factories.
pub struct CompoundRateLimiterFactory {
    rate_limiter_factories: Vec<(Key, Arc<dyn RateLimiterFactoryInterface>)>,
    keys: Vec<(Key, String)>,
}

impl std::fmt::Debug for CompoundRateLimiterFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompoundRateLimiterFactory")
            .field("factories", &self.rate_limiter_factories.len())
            .field("keys", &self.keys)
            .finish()
    }
}

impl CompoundRateLimiterFactory {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\CompoundRateLimiterFactory";

    /// `new CompoundRateLimiterFactory($rateLimiterFactories)` for a list.
    pub fn new(rate_limiter_factories: Vec<Arc<dyn RateLimiterFactoryInterface>>) -> Self {
        Self::with_keys(
            (0_i64..)
                .map(Key::from)
                .zip(rate_limiter_factories)
                .collect(),
            Vec::new(),
        )
    }

    /// `new CompoundRateLimiterFactory($rateLimiterFactories, $keys)`: the
    /// factories by name, and the keys to use for the corresponding
    /// factories, instead of the key passed to `create()`.
    pub fn with_keys(
        rate_limiter_factories: Vec<(Key, Arc<dyn RateLimiterFactoryInterface>)>,
        keys: Vec<(Key, String)>,
    ) -> Self {
        Self {
            rate_limiter_factories,
            keys,
        }
    }
}

impl RateLimiterFactoryInterface for CompoundRateLimiterFactory {
    fn create(&self, key: Option<&str>) -> Result<Arc<dyn LimiterInterface>, Error> {
        let mut rate_limiters = Vec::new();

        for (name, rate_limiter_factory) in &self.rate_limiter_factories {
            let own_key = self.keys.iter().find(|(known, _)| known == name);
            rate_limiters
                .push(rate_limiter_factory.create(own_key.map(|(_, k)| k.as_str()).or(key))?);
        }

        let unknown_names: Vec<String> = self
            .keys
            .iter()
            .filter(|(name, _)| {
                !self
                    .rate_limiter_factories
                    .iter()
                    .any(|(known, _)| known == name)
            })
            .map(|(name, _)| String::from_utf8_lossy(&name.bytes()).into_owned())
            .collect();
        if !unknown_names.is_empty() {
            return Err(Error::Logic(format!(
                "Unknown rate limiter(s) \"{}\" in the \"$keys\" argument of \"{}\".",
                unknown_names.join("\", \""),
                Self::CLASS
            )));
        }

        Ok(Arc::new(CompoundLimiter::new(rate_limiters)?))
    }
}
