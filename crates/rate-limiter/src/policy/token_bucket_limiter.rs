//! Port of Symfony\Component\RateLimiter\Policy\TokenBucketLimiter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/TokenBucketLimiter.php

use std::sync::Arc;

use crate::exception::Error;
use crate::limiter_interface::{LimiterInterface, State, state_as};
use crate::lock::LimiterLock;
use crate::php;
use crate::policy::rate::Rate;
use crate::policy::reset_limiter_trait::{self, locked};
use crate::policy::token_bucket::TokenBucket;
use crate::rate_limit::RateLimit;
use crate::reservation::Reservation;
use crate::storage::storage_interface::StorageInterface;

/// A bucket of `max_burst` tokens, refilled at `rate`.
pub struct TokenBucketLimiter {
    id: String,
    max_burst: i64,
    rate: Rate,
    storage: Arc<dyn StorageInterface>,
    lock: Option<Arc<dyn LimiterLock>>,
}

impl std::fmt::Debug for TokenBucketLimiter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenBucketLimiter")
            .field("id", &self.id)
            .field("max_burst", &self.max_burst)
            .field("rate", &self.rate)
            .finish_non_exhaustive()
    }
}

impl TokenBucketLimiter {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\Policy\\TokenBucketLimiter";

    /// The constructor's `$lock`: each call on the limiter holds it.
    #[must_use]
    pub fn with_lock(mut self, lock: Option<Arc<dyn LimiterLock>>) -> Self {
        self.lock = lock;
        self
    }

    pub fn new(id: &str, max_burst: i64, rate: Rate, storage: Arc<dyn StorageInterface>) -> Self {
        Self {
            id: id.to_owned(),
            max_burst: max_burst.min(TokenBucket::MAX_BURST_SIZE),
            rate,
            storage,
            lock: None,
        }
    }

    fn reset_at(
        &self,
        available_tokens: i64,
        now: f64,
        timer: f64,
    ) -> Result<php2rs_compatibility_tools::date::DateTimeImmutable, Error> {
        if available_tokens >= self.max_burst {
            return Ok(Self::date(now));
        }

        // the bucket refills at whole intervals from its timer, not from now
        let missing = self
            .rate
            .calculate_time_for_tokens(self.max_burst - available_tokens)?;
        Ok(Self::date((timer + php::float(missing)).ceil()))
    }

    fn date(seconds: f64) -> php2rs_compatibility_tools::date::DateTimeImmutable {
        php::date_from_seconds(seconds)
    }
}

impl LimiterInterface for TokenBucketLimiter {
    fn reserve(&self, tokens: i64, max_time: Option<f64>) -> Result<Reservation, Error> {
        if tokens > self.max_burst {
            return Err(Error::InvalidArgument(format!(
                "Cannot reserve more tokens ({tokens}) than the burst size of the rate limiter ({}).",
                self.max_burst
            )));
        }

        locked(self.lock.as_deref(), || {
            let fetched = self.storage.fetch(&self.id)?;
            let mut bucket = match fetched.as_ref().and_then(state_as::<TokenBucket>) {
                Some(bucket) => bucket,
                None => TokenBucket::new(&self.id, self.max_burst, self.rate.clone(), None)?,
            };

            bucket.configure(self.max_burst, self.rate.clone());

            let now = php::microtime();
            let available_tokens = bucket.get_available_tokens(now)?.min(self.max_burst);

            let reservation = if available_tokens >= tokens {
                // tokens are now available, update bucket
                bucket.set_tokens(available_tokens - tokens);

                let retry_after = if available_tokens == tokens {
                    // the bucket refills at whole intervals from its timer, not from now
                    bucket.get_timer() + php::float(self.rate.calculate_time_for_tokens(1)?)
                } else {
                    now
                };

                Reservation::new(
                    now,
                    RateLimit::new(
                        bucket.get_available_tokens(now)?,
                        Self::date(if available_tokens == tokens {
                            retry_after.ceil()
                        } else {
                            retry_after.floor()
                        }),
                        true,
                        self.max_burst,
                    )
                    .with_reset_at(Some(self.reset_at(
                        available_tokens - tokens,
                        now,
                        bucket.get_timer(),
                    )?)),
                )
            } else {
                // peeking with 0 tokens tells when the next token is available
                let remaining_tokens = tokens.max(1) - available_tokens;
                let wait_duration = bucket.get_timer()
                    + php::float(self.rate.calculate_time_for_tokens(remaining_tokens)?)
                    - now;

                if let Some(max_time) = max_time
                    && wait_duration > max_time
                {
                    // process needs to wait longer than set interval
                    let rate_limit = RateLimit::new(
                        available_tokens,
                        Self::date((now + wait_duration).ceil()),
                        false,
                        self.max_burst,
                    )
                    .with_reset_at(Some(self.reset_at(
                        available_tokens,
                        now,
                        bucket.get_timer(),
                    )?));

                    return Err(Error::MaxWaitDurationExceeded {
                        message: format!(
                            "The rate limiter wait time (\"{}\" seconds) is longer than the provided maximum time (\"{}\" seconds).",
                            php::int(wait_duration),
                            php::int(max_time)
                        ),
                        rate_limit: Box::new(rate_limit),
                    });
                }

                // at $now + $waitDuration all tokens will be reserved for this process,
                // so no tokens are left for other processes.
                bucket.set_tokens(available_tokens - tokens);

                Reservation::new(
                    now + wait_duration,
                    RateLimit::new(
                        0,
                        Self::date((now + wait_duration).ceil()),
                        false,
                        self.max_burst,
                    )
                    .with_reset_at(Some(self.reset_at(
                        available_tokens - tokens,
                        now,
                        bucket.get_timer(),
                    )?)),
                )
            };

            if 0 != tokens {
                self.storage.save(&(Arc::new(bucket) as State))?;
            }

            Ok(reservation)
        })
    }

    fn consume(&self, tokens: i64) -> Result<RateLimit, Error> {
        match self.reserve(tokens, Some(0.0)) {
            Ok(reservation) => Ok(reservation.get_rate_limit().clone()),
            Err(Error::MaxWaitDurationExceeded { rate_limit, .. }) => Ok(*rate_limit),
            Err(e) => Err(e),
        }
    }

    fn reset(&self) -> Result<(), Error> {
        reset_limiter_trait::reset(self.lock.as_deref(), &*self.storage, &self.id)
    }
}
