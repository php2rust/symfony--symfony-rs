//! Port of Symfony\Component\HttpFoundation\RateLimiter\RequestRateLimiterInterface.php
//! and PeekableRequestRateLimiterInterface.php: limiters that deal with
//! requests (behind the feature `rate-limiter`).
//!
//! This allows to limit on different types of information from the
//! requests.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation RateLimiter/RequestRateLimiterInterface.php RateLimiter/PeekableRequestRateLimiterInterface.php

pub mod abstract_request_rate_limiter;

pub use abstract_request_rate_limiter::AbstractRequestRateLimiter;
use symfony_rate_limiter::RateLimit;

use crate::request::Request;

/// What a request rate limiter throws: the limiters' exceptions, or what
/// reading the request throws.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// `interface RequestRateLimiterInterface`.
pub trait RequestRateLimiterInterface: Send + Sync {
    /// `consume($request)`.
    ///
    /// # Errors
    ///
    /// What the limiters or the request throw.
    fn consume(&self, request: &mut Request) -> Result<RateLimit, Error>;

    /// `reset($request)`.
    ///
    /// # Errors
    ///
    /// What the limiters or the request throw.
    fn reset(&self, request: &mut Request) -> Result<(), Error>;

    /// `$this instanceof PeekableRequestRateLimiterInterface`.
    fn as_peekable(&self) -> Option<&dyn PeekableRequestRateLimiterInterface> {
        None
    }
}

/// `interface PeekableRequestRateLimiterInterface extends
/// RequestRateLimiterInterface`.
pub trait PeekableRequestRateLimiterInterface: RequestRateLimiterInterface {
    /// `peek($request)`: the limit, consuming no token.
    ///
    /// # Errors
    ///
    /// What the limiters or the request throw.
    fn peek(&self, request: &mut Request) -> Result<RateLimit, Error>;
}
