//! Port of Symfony\Component\RateLimiter\CompoundLimiter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter CompoundLimiter.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;

use crate::exception::Error;
use crate::limiter_interface::LimiterInterface;
use crate::rate_limit::RateLimit;
use crate::reservation::Reservation;

/// Several limiters at once: a hit is accepted when all accept it. The
/// first limiter that refuses it stops the hit: the next ones do not
/// count it.
pub struct CompoundLimiter {
    limiters: Vec<Arc<dyn LimiterInterface>>,
}

impl std::fmt::Debug for CompoundLimiter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompoundLimiter")
            .field("limiters", &self.limiters.len())
            .finish()
    }
}

impl CompoundLimiter {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\CompoundLimiter";

    pub fn new(limiters: Vec<Arc<dyn LimiterInterface>>) -> Result<Self, Error> {
        if limiters.is_empty() {
            return Err(Error::Logic(format!(
                "\"{0}::{0}::__construct()\" require at least one limiter.",
                Self::CLASS
            )));
        }

        Ok(Self { limiters })
    }

    fn is_more_restrictive(rate_limit: &RateLimit, minimal_rate_limit: &RateLimit) -> bool {
        if rate_limit.is_accepted() != minimal_rate_limit.is_accepted() {
            return !rate_limit.is_accepted();
        }

        // the latest retry-after is when all the refusing limiters accept the hit again
        if !rate_limit.is_accepted()
            && rate_limit.get_retry_after() != minimal_rate_limit.get_retry_after()
        {
            return rate_limit.get_retry_after() > minimal_rate_limit.get_retry_after();
        }

        if rate_limit.get_remaining_tokens() != minimal_rate_limit.get_remaining_tokens() {
            return rate_limit.get_remaining_tokens() < minimal_rate_limit.get_remaining_tokens();
        }

        rate_limit.get_retry_after() > minimal_rate_limit.get_retry_after()
    }
}

impl LimiterInterface for CompoundLimiter {
    fn reserve(&self, _tokens: i64, _max_time: Option<f64>) -> Result<Reservation, Error> {
        Err(Error::ReserveNotSupported(Self::CLASS.to_owned()))
    }

    fn consume(&self, tokens: i64) -> Result<RateLimit, Error> {
        let mut minimal_rate_limit: Option<RateLimit> = None;
        let mut reset_at: Option<DateTimeImmutable> = None;
        for limiter in &self.limiters {
            let rate_limit = limiter.consume(tokens)?;

            // the latest reset time is when all the consulted limiters are back to their full capacity
            if let Some(limiter_reset_at) = rate_limit.get_reset_at()
                && reset_at
                    .as_ref()
                    .is_none_or(|latest| limiter_reset_at > latest)
            {
                reset_at = Some(limiter_reset_at.clone());
            }

            if !rate_limit.is_accepted() {
                minimal_rate_limit = Some(rate_limit);
                break;
            }

            if minimal_rate_limit
                .as_ref()
                .is_none_or(|minimal| Self::is_more_restrictive(&rate_limit, minimal))
            {
                minimal_rate_limit = Some(rate_limit);
            }
        }

        let minimal_rate_limit =
            minimal_rate_limit.ok_or_else(|| Error::Logic("No limiter.".to_owned()))?;

        Ok(minimal_rate_limit.with_reset_at(reset_at))
    }

    fn reset(&self) -> Result<(), Error> {
        for limiter in &self.limiters {
            limiter.reset()?;
        }
        Ok(())
    }
}
