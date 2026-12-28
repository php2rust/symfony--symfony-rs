//! Port of Symfony\Component\RateLimiter\RateLimit.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter RateLimit.php

use php2rs_compatibility_tools::date::DateTimeImmutable;

use crate::exception::Error;
use crate::php;

/// What a limiter answered: whether the hit is accepted, the tokens left,
/// and when to retry.
#[derive(Debug, Clone, PartialEq)]
pub struct RateLimit {
    available_tokens: i64,
    retry_after: DateTimeImmutable,
    accepted: bool,
    limit: i64,
    reset_at: Option<DateTimeImmutable>,
}

impl RateLimit {
    pub fn new(
        available_tokens: i64,
        retry_after: DateTimeImmutable,
        accepted: bool,
        limit: i64,
    ) -> Self {
        Self {
            available_tokens,
            retry_after,
            accepted,
            limit,
            reset_at: None,
        }
    }

    /// The constructor's `$resetAt`.
    #[must_use]
    pub fn with_reset_at(mut self, reset_at: Option<DateTimeImmutable>) -> Self {
        self.reset_at = reset_at;
        self
    }

    pub fn is_accepted(&self) -> bool {
        self.accepted
    }

    /// `ensureAccepted()`: this rate limit, or the
    /// `RateLimitExceededException` when it is not accepted.
    pub fn ensure_accepted(&self) -> Result<&Self, Error> {
        if !self.accepted {
            return Err(Error::RateLimitExceeded(Box::new(self.clone())));
        }
        Ok(self)
    }

    pub fn get_retry_after(&self) -> &DateTimeImmutable {
        &self.retry_after
    }

    pub fn get_remaining_tokens(&self) -> i64 {
        self.available_tokens
    }

    pub fn get_limit(&self) -> i64 {
        self.limit
    }

    /// `getResetAt()`: when the limiter is back to its full capacity, or
    /// `None` if the policy has no such moment.
    pub fn get_reset_at(&self) -> Option<&DateTimeImmutable> {
        self.reset_at.as_ref()
    }

    /// `wait()`: sleeps until the retry-after time.
    pub fn wait(&self) {
        let mut delta = php::seconds_of(&self.retry_after) - php::microtime();
        if delta <= 0.0 {
            return;
        }

        // on 32-bit platforms, usleep() cannot take more than about 35 minutes
        let seconds = php::int(delta);
        if 1 <= seconds {
            php::sleep(seconds);
            delta -= php::float(seconds);
        }

        php::usleep(php::int((delta * 1e6).ceil()));
    }
}
