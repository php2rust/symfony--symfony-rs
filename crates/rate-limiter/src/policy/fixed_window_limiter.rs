//! Port of Symfony\Component\RateLimiter\Policy\FixedWindowLimiter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/FixedWindowLimiter.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::date_interval::DateInterval;

use crate::exception::Error;
use crate::limiter_interface::{LimiterInterface, State, state_as};
use crate::lock::LimiterLock;
use crate::php;
use crate::policy::calendar_aligned_window::CalendarAlignedWindow;
use crate::policy::reset_limiter_trait::{self, locked};
use crate::policy::window::Window;
use crate::rate_limit::RateLimit;
use crate::reservation::Reservation;
use crate::storage::storage_interface::StorageInterface;
use crate::util::time_util;

/// At most `limit` hits in each window of `interval`.
pub struct FixedWindowLimiter {
    id: String,
    limit: i64,
    interval_in_seconds: i64,
    interval: DateInterval,
    storage: Arc<dyn StorageInterface>,
    lock: Option<Arc<dyn LimiterLock>>,
    anchor_at: Option<DateTimeImmutable>,
}

impl std::fmt::Debug for FixedWindowLimiter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FixedWindowLimiter")
            .field("id", &self.id)
            .field("limit", &self.limit)
            .field("interval", &self.interval)
            .field("anchor_at", &self.anchor_at)
            .finish_non_exhaustive()
    }
}

/// The window a fixed window limiter keeps: a plain one, or one aligned
/// on the calendar.
enum FixedWindow {
    Plain(Window),
    Calendar(Box<CalendarAlignedWindow>),
}

impl FixedWindow {
    fn get_available_tokens(&self, now: f64) -> i64 {
        match self {
            Self::Plain(window) => window.get_available_tokens(now),
            Self::Calendar(window) => window.get_available_tokens(now),
        }
    }

    fn calculate_time_for_tokens(&self, tokens: i64, now: f64) -> Result<i64, Error> {
        match self {
            Self::Plain(window) => Ok(window.calculate_time_for_tokens(tokens, now)),
            Self::Calendar(window) => window.calculate_time_for_tokens(tokens, now),
        }
    }

    fn calculate_availability_time(&self, tokens: i64, now: f64) -> Result<f64, Error> {
        match self {
            Self::Plain(window) => Ok(window.calculate_availability_time(tokens, now)),
            Self::Calendar(window) => window.calculate_availability_time(tokens, now),
        }
    }

    fn add(&mut self, tokens: i64, now: f64) {
        match self {
            Self::Plain(window) => window.add(tokens, Some(now)),
            Self::Calendar(window) => window.add(tokens),
        }
    }

    fn into_state(self) -> State {
        match self {
            Self::Plain(window) => Arc::new(window),
            Self::Calendar(window) => Arc::new(*window),
        }
    }
}

impl FixedWindowLimiter {
    pub const CLASS: &'static str = "Symfony\\Component\\RateLimiter\\Policy\\FixedWindowLimiter";

    /// The constructor's `$lock`: each call on the limiter holds it.
    #[must_use]
    pub fn with_lock(mut self, lock: Option<Arc<dyn LimiterLock>>) -> Self {
        self.lock = lock;
        self
    }

    /// `new FixedWindowLimiter($id, $limit, $interval, $storage, null,
    /// $anchorAt)`.
    pub fn new(
        id: &str,
        limit: i64,
        interval: DateInterval,
        storage: Arc<dyn StorageInterface>,
        anchor_at: Option<DateTimeImmutable>,
    ) -> Result<Self, Error> {
        if limit < 1 {
            return Err(Error::InvalidArgument(format!(
                "Cannot set the limit of \"{}\" to 0, as that would never accept any hit.",
                Self::CLASS
            )));
        }

        if anchor_at.is_some() && 0 == interval.y && 0 == interval.m {
            return Err(Error::InvalidArgument(format!(
                "The \"anchorAt\" option of \"{}\" requires an interval of at least one month.",
                Self::CLASS
            )));
        }

        let interval_in_seconds = time_util::date_interval_to_seconds(&interval)?;
        if interval_in_seconds < 1 {
            return Err(Error::InvalidInterval(format!(
                "The interval must be positive integer, \"{interval_in_seconds}\" given."
            )));
        }

        Ok(Self {
            id: id.to_owned(),
            limit,
            interval_in_seconds,
            interval,
            storage,
            lock: None,
            anchor_at,
        })
    }

    /// `getAvailableTokens($hitCount)`.
    pub fn get_available_tokens(&self, hit_count: i64) -> i64 {
        self.limit - hit_count
    }

    fn window(&self, now: f64) -> Result<FixedWindow, Error> {
        let fetched = self.storage.fetch(&self.id)?;

        if let Some(anchor_at) = &self.anchor_at {
            let now_dt = php::date_from_seconds(now.trunc());
            let mut window = match fetched.as_ref().and_then(state_as::<CalendarAlignedWindow>) {
                Some(window) if now_dt >= *window.get_period_start() => window,
                _ => {
                    let (period_start, period_end) = self.compute_period(anchor_at, &now_dt)?;
                    CalendarAlignedWindow::new(
                        &self.id,
                        self.limit,
                        period_start,
                        period_end,
                        self.interval,
                    )
                }
            };
            window.configure(self.interval, self.limit, anchor_at, now)?;
            return Ok(FixedWindow::Calendar(Box::new(window)));
        }

        Ok(FixedWindow::Plain(
            match fetched.as_ref().and_then(state_as::<Window>) {
                Some(mut window) => {
                    window.configure(self.interval_in_seconds, self.limit);
                    window
                }
                None => Window::new(&self.id, self.interval_in_seconds, self.limit, Some(now)),
            },
        ))
    }

    fn reset_at(&self, window: &FixedWindow, now: f64) -> Result<DateTimeImmutable, Error> {
        if window.get_available_tokens(now) >= self.limit {
            return Ok(php::date_from_seconds(now));
        }

        // the window's end is fixed, so the reset must not drift as the clock advances inside it
        Ok(php::date_from_seconds(
            window.calculate_availability_time(self.limit, now)?.ceil(),
        ))
    }

    fn compute_period(
        &self,
        anchor_at: &DateTimeImmutable,
        now: &DateTimeImmutable,
    ) -> Result<(DateTimeImmutable, DateTimeImmutable), Error> {
        let mut period_start = anchor_at.clone();
        let mut period_end = period_start.add(&self.interval)?;

        if period_end <= *now {
            loop {
                period_start = period_end;
                period_end = period_start.add(&self.interval)?;
                if period_end > *now {
                    break;
                }
            }

            return Ok((period_start, period_end));
        }

        while period_start > *now {
            period_end = period_start;
            period_start = period_end.sub(&self.interval)?;
        }

        Ok((period_start, period_end))
    }

    fn message(wait_duration: i64, max_time: f64) -> String {
        format!(
            "The rate limiter wait time (\"{wait_duration}\" seconds) is longer than the provided maximum time (\"{}\" seconds).",
            php::int(max_time)
        )
    }
}

impl LimiterInterface for FixedWindowLimiter {
    fn reserve(&self, tokens: i64, max_time: Option<f64>) -> Result<Reservation, Error> {
        if tokens > self.limit {
            return Err(Error::InvalidArgument(format!(
                "Cannot reserve more tokens ({tokens}) than the size of the rate limiter ({}).",
                self.limit
            )));
        }

        locked(self.lock.as_deref(), || {
            let now = php::microtime();
            let mut window = self.window(now)?;

            let available_tokens = window.get_available_tokens(now);
            // the window rounds waits up to the second, so measuring them from the start of the current second gives the instant rounded up
            let second = now.floor();

            let reservation = if 0 == tokens {
                let wait_duration = window.calculate_time_for_tokens(1, now)?;
                let retry_after = if available_tokens > 0 {
                    second
                } else {
                    second + php::float(window.calculate_time_for_tokens(1, second)?)
                };
                Reservation::new(
                    now + php::float(wait_duration),
                    RateLimit::new(
                        window.get_available_tokens(now),
                        php::date_from_seconds(retry_after),
                        true,
                        self.limit,
                    )
                    .with_reset_at(Some(self.reset_at(&window, now)?)),
                )
            } else if available_tokens >= tokens {
                window.add(tokens, now);

                let mut retry_after = second;
                if available_tokens == tokens {
                    retry_after += php::float(window.calculate_time_for_tokens(1, second)?);
                }

                Reservation::new(
                    now,
                    RateLimit::new(
                        window.get_available_tokens(now),
                        php::date_from_seconds(retry_after),
                        true,
                        self.limit,
                    )
                    .with_reset_at(Some(self.reset_at(&window, now)?)),
                )
            } else {
                let wait_duration = window.calculate_time_for_tokens(tokens, now)?;
                let retry_after = php::date_from_seconds(
                    second + php::float(window.calculate_time_for_tokens(tokens, second)?),
                );

                // the tokens are not available yet, even when the computed wait is 0 at the end of a window
                if let Some(max_time) = max_time
                    && (0.0 == max_time || php::float(wait_duration) > max_time)
                {
                    // process needs to wait longer than set interval
                    return Err(Error::MaxWaitDurationExceeded {
                        message: Self::message(wait_duration, max_time),
                        rate_limit: Box::new(
                            RateLimit::new(
                                window.get_available_tokens(now),
                                retry_after,
                                false,
                                self.limit,
                            )
                            .with_reset_at(Some(self.reset_at(&window, now)?)),
                        ),
                    });
                }

                window.add(tokens, now);

                Reservation::new(
                    now + php::float(wait_duration),
                    RateLimit::new(
                        window.get_available_tokens(now),
                        retry_after,
                        false,
                        self.limit,
                    )
                    .with_reset_at(Some(self.reset_at(&window, now)?)),
                )
            };

            if 0 != tokens {
                self.storage.save(&window.into_state())?;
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
