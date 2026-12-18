//! `Symfony\Component\Tui\Loop\TickScheduler`: the internal scheduler for
//! repeat callbacks executed from the TUI tick.
//!
//! Upstream: symfony/tui Loop/TickScheduler.php

use std::fmt;

use indexmap::IndexMap;
use php_value::clock;
use php_value::numeric::float_to_string;

use crate::exception::{Exception, Result};
use crate::php;

/// One scheduled callback.
struct Scheduled {
    callback: Box<dyn FnMut()>,
    interval: f64,
    next_run_at: f64,
}

/// `TickScheduler`.
#[derive(Default)]
pub struct TickScheduler {
    counter: i64,
    intervals: IndexMap<String, Scheduled>,
}

impl fmt::Debug for TickScheduler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TickScheduler")
            .field("counter", &self.counter)
            .field("intervals", &self.intervals.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl TickScheduler {
    /// `new TickScheduler()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs `callback` every `interval_seconds` from the TUI tick; returns
    /// the id to cancel it with.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the interval is not greater than 0.
    pub fn schedule(
        &mut self,
        callback: impl FnMut() + 'static,
        interval_seconds: f64,
    ) -> Result<String> {
        if interval_seconds <= 0.0 {
            return Err(Exception::InvalidArgument(format!(
                "Interval must be greater than 0, got \"{}\".",
                float_to_string(interval_seconds)
            )));
        }

        self.counter += 1;
        let id = format!("interval-{}", self.counter);
        self.intervals.insert(
            id.clone(),
            Scheduled {
                callback: Box::new(callback),
                interval: interval_seconds,
                next_run_at: clock::microtime() + interval_seconds,
            },
        );

        Ok(id)
    }

    /// `cancel()`.
    pub fn cancel(&mut self, id: &str) {
        self.intervals.shift_remove(id);
    }

    /// Runs the callbacks that are due at `now` (default `microtime(true)`).
    pub fn run_due(&mut self, now: Option<f64>) {
        if self.intervals.is_empty() {
            return;
        }

        let now = now.unwrap_or_else(clock::microtime);
        let ids: Vec<String> = self.intervals.keys().cloned().collect();

        for id in ids {
            let Some(interval) = self.intervals.get_mut(&id) else {
                continue;
            };

            if interval.next_run_at > now {
                continue;
            }

            // Advance from the time this run was due, not from the moment the
            // loop got round to it. The loop polls on its own cadence, so
            // restarting the period at $now hands every late wake-up to the
            // next one and the callback falls further behind for good.
            let mut next_run_at = interval.next_run_at + interval.interval;

            if next_run_at <= now {
                // Whole periods went by unserved (a stalled loop, a suspended
                // process). Skip them and line up on the next one instead of
                // firing a burst to catch up.
                let missed = php::int_floor((now - interval.next_run_at) / interval.interval);
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "PHP multiplies the int by the float"
                )]
                let periods = missed
                    .checked_add(1)
                    .map_or(i64::MAX as f64 + 1.0, |periods| periods as f64);
                next_run_at = interval.next_run_at + periods * interval.interval;
            }

            interval.next_run_at = next_run_at;
            (interval.callback)();
        }
    }

    /// The seconds until the next callback is due at `now` (default
    /// `microtime(true)`), at least 0.001; `None` without callbacks.
    #[must_use]
    pub fn get_next_delay(&self, now: Option<f64>) -> Option<f64> {
        let next_at = self
            .intervals
            .values()
            .map(|interval| interval.next_run_at)
            .reduce(php::min)?;

        let now = now.unwrap_or_else(clock::microtime);

        Some(php::max(0.001, next_at - now))
    }
}
