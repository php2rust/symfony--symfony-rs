//! `Symfony\Component\Tui\Loop\TickScheduler`: the internal scheduler for
//! repeat callbacks executed from the TUI tick.
//!
//! Upstream: symfony/tui Loop/TickScheduler.php
#![expect(
    clippy::disallowed_types,
    reason = "a run calls the callback without the schedule borrowed, so the callback may schedule and cancel"
)]

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::clock;
use php2rs_compatibility_tools::value::numeric::float_to_string;

use crate::exception::{Exception, Result};
use crate::php;

/// A scheduled callback, shared with the run that calls it.
type Callback = Rc<RefCell<dyn FnMut()>>;

/// One scheduled callback.
#[derive(Clone)]
struct Scheduled {
    callback: Callback,
    interval: f64,
    next_run_at: f64,
}

/// `TickScheduler`.
///
/// Its methods take `&self`, as the callbacks it runs may schedule and
/// cancel on it.
#[derive(Default)]
pub struct TickScheduler {
    counter: Cell<i64>,
    intervals: RefCell<IndexMap<String, Scheduled>>,
}

impl fmt::Debug for TickScheduler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TickScheduler")
            .field("counter", &self.counter.get())
            .field(
                "intervals",
                &self.intervals.borrow().keys().collect::<Vec<_>>(),
            )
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
        &self,
        callback: impl FnMut() + 'static,
        interval_seconds: f64,
    ) -> Result<String> {
        if interval_seconds <= 0.0 {
            return Err(Exception::InvalidArgument(format!(
                "Interval must be greater than 0, got \"{}\".",
                float_to_string(interval_seconds)
            )));
        }

        self.counter.set(self.counter.get() + 1);
        let id = format!("interval-{}", self.counter.get());
        self.intervals.borrow_mut().insert(
            id.clone(),
            Scheduled {
                callback: Rc::new(RefCell::new(callback)),
                interval: interval_seconds,
                next_run_at: clock::microtime() + interval_seconds,
            },
        );

        Ok(id)
    }

    /// `cancel()`.
    pub fn cancel(&self, id: &str) {
        self.intervals.borrow_mut().shift_remove(id);
    }

    /// Runs the callbacks that are due at `now` (default `microtime(true)`).
    pub fn run_due(&self, now: Option<f64>) {
        if self.intervals.borrow().is_empty() {
            return;
        }

        let now = now.unwrap_or_else(clock::microtime);
        let intervals: Vec<(String, Scheduled)> = self
            .intervals
            .borrow()
            .iter()
            .map(|(id, interval)| (id.clone(), interval.clone()))
            .collect();

        for (id, interval) in intervals {
            if !self.intervals.borrow().contains_key(&id) {
                continue;
            }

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

            if let Some(scheduled) = self.intervals.borrow_mut().get_mut(&id) {
                scheduled.next_run_at = next_run_at;
            }
            // A callback running again from inside itself is skipped.
            if let Ok(mut callback) = interval.callback.try_borrow_mut() {
                callback();
            }
        }
    }

    /// The seconds until the next callback is due at `now` (default
    /// `microtime(true)`), at least 0.001; `None` without callbacks.
    #[must_use]
    pub fn get_next_delay(&self, now: Option<f64>) -> Option<f64> {
        let next_at = self
            .intervals
            .borrow()
            .values()
            .map(|interval| interval.next_run_at)
            .reduce(php::min)?;

        let now = now.unwrap_or_else(clock::microtime);

        Some(php::max(0.001, next_at - now))
    }
}
