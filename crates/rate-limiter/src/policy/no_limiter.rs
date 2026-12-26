//! Port of Symfony\Component\RateLimiter\Policy\NoLimiter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/NoLimiter.php

use crate::exception::Error;
use crate::limiter_interface::LimiterInterface;
use crate::php;
use crate::rate_limit::RateLimit;
use crate::reservation::Reservation;

/// A limiter that accepts every hit.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoLimiter;

impl NoLimiter {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\Policy\\NoLimiter";
}

impl LimiterInterface for NoLimiter {
    fn reserve(&self, _tokens: i64, _max_time: Option<f64>) -> Result<Reservation, Error> {
        let now = php::microtime();

        Ok(Reservation::new(
            now,
            RateLimit::new(i64::MAX, php::date_in_default_timezone(now), true, i64::MAX),
        ))
    }

    fn consume(&self, _tokens: i64) -> Result<RateLimit, Error> {
        Ok(RateLimit::new(
            i64::MAX,
            php::date_in_default_timezone(php::microtime()),
            true,
            i64::MAX,
        ))
    }

    fn reset(&self) -> Result<(), Error> {
        Ok(())
    }
}
