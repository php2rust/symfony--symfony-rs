//! Port of Symfony\Component\RateLimiter\Policy\SlidingWindowLimiter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/SlidingWindowLimiter.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::date_interval::DateInterval;

use crate::exception::Error;
use crate::limiter_interface::{LimiterInterface, State, state_as};
use crate::lock::LimiterLock;
use crate::php;
use crate::policy::reset_limiter_trait::{self, locked};
use crate::policy::sliding_window::SlidingWindow;
use crate::rate_limit::RateLimit;
use crate::reservation::Reservation;
use crate::storage::storage_interface::StorageInterface;
use crate::util::time_util;

/// At most `limit` hits in any window of `interval`, the hits of the
/// previous window fading out during the current one.
pub struct SlidingWindowLimiter {
    id: String,
    limit: i64,
    interval: i64,
    storage: Arc<dyn StorageInterface>,
    lock: Option<Arc<dyn LimiterLock>>,
}

impl std::fmt::Debug for SlidingWindowLimiter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlidingWindowLimiter")
            .field("id", &self.id)
            .field("limit", &self.limit)
            .field("interval", &self.interval)
            .finish_non_exhaustive()
    }
}

impl SlidingWindowLimiter {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\Policy\\SlidingWindowLimiter";

    /// The constructor's `$lock`: each call on the limiter holds it.
    #[must_use]
    pub fn with_lock(mut self, lock: Option<Arc<dyn LimiterLock>>) -> Self {
        self.lock = lock;
        self
    }

    pub fn new(
        id: &str,
        limit: i64,
        interval: &DateInterval,
        storage: Arc<dyn StorageInterface>,
    ) -> Result<Self, Error> {
        if limit < 1 {
            return Err(Error::InvalidArgument(format!(
                "Cannot set the limit of \"{}\" to 0, as that would never accept any hit.",
                Self::CLASS
            )));
        }

        let interval = time_util::date_interval_to_seconds(interval)?;
        if interval < 1 {
            return Err(Error::InvalidInterval(format!(
                "The interval must be positive integer, \"{interval}\" given."
            )));
        }

        Ok(Self {
            id: id.to_owned(),
            limit,
            interval,
            storage,
            lock: None,
        })
    }

    fn get_available_tokens(&self, hit_count: i64) -> i64 {
        self.limit - hit_count
    }

    fn rate_limit(
        &self,
        available_tokens: i64,
        retry_after: f64,
        accepted: bool,
        reset_at: DateTimeImmutable,
    ) -> RateLimit {
        RateLimit::new(
            available_tokens,
            php::date_from_seconds(retry_after),
            accepted,
            self.limit,
        )
        .with_reset_at(Some(reset_at))
    }

    fn reset_at(window: &SlidingWindow, now: f64) -> DateTimeImmutable {
        if window.get_hit_count() == 0 {
            return php::date_from_seconds(now);
        }

        // the decay crosses below one hit strictly after that instant
        php::date_from_seconds(php::float(
            php::int(now.max(window.get_full_capacity_time())) + 1,
        ))
    }
}

impl LimiterInterface for SlidingWindowLimiter {
    fn reserve(&self, tokens: i64, max_time: Option<f64>) -> Result<Reservation, Error> {
        if tokens > self.limit {
            return Err(Error::InvalidArgument(format!(
                "Cannot reserve more tokens ({tokens}) than the size of the rate limiter ({}).",
                self.limit
            )));
        }

        locked(self.lock.as_deref(), || {
            let fetched = self.storage.fetch(&self.id)?;
            let mut window = match fetched.as_ref().and_then(state_as::<SlidingWindow>) {
                Some(window) => window,
                None => SlidingWindow::new(&self.id, self.interval)?,
            };

            // before the expiry check, so that the next window gets the size too
            window.configure(self.limit);

            if window.is_expired() {
                window = SlidingWindow::create_from_previous_window(&window, self.interval)?;
            }

            let now = php::microtime();
            let hit_count = window.get_hit_count();
            let available_tokens = self.get_available_tokens(hit_count);
            if 0 == tokens {
                let reset_duration = window.calculate_time_for_tokens(self.limit, 1);
                let reset_time = if available_tokens > 0 {
                    now.floor()
                } else {
                    (now + reset_duration).ceil()
                };

                return Ok(Reservation::new(
                    now,
                    self.rate_limit(
                        available_tokens,
                        reset_time,
                        true,
                        Self::reset_at(&window, now),
                    ),
                ));
            }
            let reservation = if available_tokens >= tokens {
                window.add(tokens);

                let mut retry_after = now;
                if available_tokens == tokens {
                    retry_after += window.calculate_time_for_tokens(self.limit, 1);
                }

                Reservation::new(
                    now,
                    self.rate_limit(
                        self.get_available_tokens(window.get_hit_count()),
                        if available_tokens == tokens {
                            retry_after.ceil()
                        } else {
                            retry_after.floor()
                        },
                        true,
                        Self::reset_at(&window, now),
                    ),
                )
            } else {
                let wait_duration = window.calculate_time_for_tokens(self.limit, tokens);

                // the tokens are not available yet, even when the computed wait is 0 at the end of a window
                if let Some(max_time) = max_time
                    && (0.0 == max_time || wait_duration > max_time)
                {
                    // process needs to wait longer than set interval
                    return Err(Error::MaxWaitDurationExceeded {
                        message: format!(
                            "The rate limiter wait time (\"{}\" seconds) is longer than the provided maximum time (\"{}\" seconds).",
                            php::int(wait_duration),
                            php::int(max_time)
                        ),
                        rate_limit: Box::new(self.rate_limit(
                            self.get_available_tokens(window.get_hit_count()),
                            (now + wait_duration).ceil(),
                            false,
                            Self::reset_at(&window, now),
                        )),
                    });
                }

                window.add(tokens);

                Reservation::new(
                    now + wait_duration,
                    self.rate_limit(
                        self.get_available_tokens(window.get_hit_count()),
                        (now + wait_duration).ceil(),
                        false,
                        Self::reset_at(&window, now),
                    ),
                )
            };

            self.storage.save(&(Arc::new(window) as State))?;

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
