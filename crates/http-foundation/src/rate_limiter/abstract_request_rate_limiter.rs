//! Port of Symfony\Component\HttpFoundation\RateLimiter\AbstractRequestRateLimiter.php:
//! an implementation of `PeekableRequestRateLimiterInterface` that fits
//! most use-cases.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation RateLimiter/AbstractRequestRateLimiter.php
//!
//! The abstract class is a trait with `getLimiters()` to implement; every
//! type that implements it is a peekable request rate limiter.

use std::sync::Arc;

use symfony_rate_limiter::policy::no_limiter::NoLimiter;
use symfony_rate_limiter::{LimiterInterface, RateLimit};

use super::{Error, PeekableRequestRateLimiterInterface, RequestRateLimiterInterface};
use crate::request::Request;

/// `abstract class AbstractRequestRateLimiter implements
/// PeekableRequestRateLimiterInterface`.
pub trait AbstractRequestRateLimiter: Send + Sync {
    /// `getLimiters($request)`: a set of limiters using keys extracted
    /// from the request.
    ///
    /// # Errors
    ///
    /// What making the limiters or reading the request throws.
    fn get_limiters(&self, request: &mut Request) -> Result<Vec<Arc<dyn LimiterInterface>>, Error>;

    /// `reset($request)`: resets every limiter. A subclass may override it.
    ///
    /// # Errors
    ///
    /// What the limiters throw.
    fn reset_limiters(&self, request: &mut Request) -> Result<(), Error> {
        for limiter in self.get_limiters(request)? {
            limiter.reset()?;
        }
        Ok(())
    }
}

/// `doConsume($request, $tokens)`.
fn do_consume<T: AbstractRequestRateLimiter + ?Sized>(
    limiter: &T,
    request: &mut Request,
    tokens: i64,
) -> Result<RateLimit, Error> {
    let mut limiters = limiter.get_limiters(request)?;
    if limiters.is_empty() {
        limiters = vec![Arc::new(NoLimiter)];
    }

    let mut minimal_rate_limit: Option<RateLimit> = None;
    for limiter in limiters {
        let rate_limit = limiter.consume(tokens)?;

        minimal_rate_limit = Some(match minimal_rate_limit {
            Some(minimal) => get_minimal_rate_limit(minimal, rate_limit),
            None => rate_limit,
        });
    }

    Ok(minimal_rate_limit.unwrap_or_else(|| unreachable!("at least one limiter")))
}

/// `getMinimalRateLimit($first, $second)`.
fn get_minimal_rate_limit(first: RateLimit, second: RateLimit) -> RateLimit {
    if first.is_accepted() != second.is_accepted() {
        return if first.is_accepted() { second } else { first };
    }

    let first_remaining_tokens = first.get_remaining_tokens();
    let second_remaining_tokens = second.get_remaining_tokens();

    if first_remaining_tokens == second_remaining_tokens {
        return if first.get_retry_after() < second.get_retry_after() {
            second
        } else {
            first
        };
    }

    if first_remaining_tokens > second_remaining_tokens {
        second
    } else {
        first
    }
}

impl<T: AbstractRequestRateLimiter> RequestRateLimiterInterface for T {
    fn consume(&self, request: &mut Request) -> Result<RateLimit, Error> {
        do_consume(self, request, 1)
    }

    fn reset(&self, request: &mut Request) -> Result<(), Error> {
        self.reset_limiters(request)
    }

    fn as_peekable(&self) -> Option<&dyn PeekableRequestRateLimiterInterface> {
        Some(self)
    }
}

impl<T: AbstractRequestRateLimiter> PeekableRequestRateLimiterInterface for T {
    fn peek(&self, request: &mut Request) -> Result<RateLimit, Error> {
        do_consume(self, request, 0)
    }
}
