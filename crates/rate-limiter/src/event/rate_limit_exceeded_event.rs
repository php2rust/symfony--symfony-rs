//! Port of Symfony\Component\RateLimiter\Event\RateLimitExceededEvent.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Event/RateLimitExceededEvent.php

use symfony_event_dispatcher_contracts::EventObject;

use crate::rate_limit::RateLimit;

/// Dispatched when a caller rejects a hit that a rate limiter denied.
///
/// A denied hit is not a rejection by itself. Callers decide what to do
/// with it, so this event is dispatched by them, not by the limiters.
#[derive(Debug, Clone, PartialEq)]
pub struct RateLimitExceededEvent {
    rate_limit: RateLimit,
    limiter_name: Option<String>,
    key: Option<String>,
}

impl RateLimitExceededEvent {
    pub const CLASS: &'static str =
        "Symfony\\Component\\RateLimiter\\Event\\RateLimitExceededEvent";

    pub const fn new(
        rate_limit: RateLimit,
        limiter_name: Option<String>,
        key: Option<String>,
    ) -> Self {
        Self {
            rate_limit,
            limiter_name,
            key,
        }
    }

    pub const fn get_rate_limit(&self) -> &RateLimit {
        &self.rate_limit
    }

    pub fn get_limiter_name(&self) -> Option<&str> {
        self.limiter_name.as_deref()
    }

    /// The key that was consumed, when known. Its format is defined by the
    /// caller.
    pub fn get_key(&self) -> Option<&str> {
        self.key.as_deref()
    }
}

impl EventObject for RateLimitExceededEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn is_propagation_stopped(&self) -> bool {
        false
    }
}
