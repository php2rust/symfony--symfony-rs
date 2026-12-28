//! `Symfony\Component\Tui\Loop\AdaptativeTicker`: drives the main TUI tick
//! interval using adaptive scheduling.
//!
//! Upstream: symfony/tui Loop/AdaptativeTicker.php
#![expect(
    clippy::disallowed_types,
    reason = "the ticker and its event loop callback share the schedule, which the loop holds weakly, as upstream's \\WeakReference"
)]

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use php2rs_compatibility_tools::value::Thrown;
use revolt_event_loop::EventLoop;

use super::TickRuntimeInterface;

const MIN_INTERVAL: f64 = 0.001;

/// The ticker's runtime and schedule: what the event loop callback reaches
/// through its weak reference.
struct Schedule {
    runtime: Rc<RefCell<dyn TickRuntimeInterface>>,
    callback_id: Option<String>,
    interval: Option<f64>,
}

/// `AdaptativeTicker`.
///
/// Dropping it cancels its callback, as upstream's `__destruct()`.
pub struct AdaptativeTicker {
    schedule: Rc<RefCell<Schedule>>,
    active_tick_interval: f64,
    idle_tick_interval: f64,
}

impl AdaptativeTicker {
    /// `new AdaptativeTicker($runtime)`, with the default intervals: 0.01s
    /// when active, 0.25s when idle.
    pub fn new(runtime: Rc<RefCell<dyn TickRuntimeInterface>>) -> Self {
        Self::with_intervals(runtime, 0.01, 0.25)
    }

    /// `new AdaptativeTicker($runtime, $activeTickInterval, $idleTickInterval)`.
    pub fn with_intervals(
        runtime: Rc<RefCell<dyn TickRuntimeInterface>>,
        active_tick_interval: f64,
        idle_tick_interval: f64,
    ) -> Self {
        Self {
            schedule: Rc::new(RefCell::new(Schedule {
                runtime,
                callback_id: None,
                interval: None,
            })),
            active_tick_interval,
            idle_tick_interval,
        }
    }

    /// `refresh()`.
    ///
    /// # Errors
    ///
    /// What `EventLoop::repeat()` throws; it does not for the intervals the
    /// ticker computes, which are at least 0.001.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's signature: Tui passes each of its states"
    )]
    pub fn refresh(
        &self,
        running: bool,
        render_requested: bool,
        next_scheduled_delay: Option<f64>,
        has_tick_callback: bool,
        last_tick_busy_hint: Option<bool>,
    ) -> Result<(), Thrown> {
        self.set_interval(self.compute_desired_interval(
            running,
            render_requested,
            next_scheduled_delay,
            has_tick_callback,
            last_tick_busy_hint,
        ))
    }

    /// `stop()`.
    pub fn stop(&self) {
        // A null interval only cancels: no callback is registered.
        drop(self.set_interval(None));
    }

    /// The current interval, `null` when no callback is scheduled. Rust only:
    /// upstream's tests read the private `$interval` by reflection.
    pub fn get_interval(&self) -> Option<f64> {
        self.schedule.borrow().interval
    }

    /// The scheduled callback's id. Rust only: upstream's tests read the
    /// private `$callbackId` by reflection.
    pub fn get_callback_id(&self) -> Option<String> {
        self.schedule.borrow().callback_id.clone()
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's signature, as refresh()"
    )]
    fn compute_desired_interval(
        &self,
        running: bool,
        render_requested: bool,
        next_scheduled_delay: Option<f64>,
        has_tick_callback: bool,
        last_tick_busy_hint: Option<bool>,
    ) -> Option<f64> {
        if !running {
            return None;
        }

        let mut interval = render_requested.then_some(self.active_tick_interval);

        if let Some(delay) = next_scheduled_delay {
            interval = Some(php_min(interval.unwrap_or(delay), delay));
        }

        if has_tick_callback {
            match last_tick_busy_hint {
                Some(true) => {
                    let active = self.active_tick_interval;
                    interval = Some(php_min(interval.unwrap_or(active), active));
                }
                None => {
                    let idle = self.idle_tick_interval;
                    interval = Some(php_min(interval.unwrap_or(idle), idle));
                }
                Some(false) => {}
            }
        }

        interval.map(|interval| php_max(MIN_INTERVAL, interval))
    }

    fn set_interval(&self, interval: Option<f64>) -> Result<(), Thrown> {
        let Some(interval) = interval else {
            let mut schedule = self.schedule.borrow_mut();
            if let Some(callback_id) = schedule.callback_id.take() {
                EventLoop::cancel(&callback_id);
            }
            schedule.interval = None;

            return Ok(());
        };

        let mut schedule = self.schedule.borrow_mut();
        if schedule
            .interval
            .is_some_and(|current| (current - interval).abs() < 0.0001)
        {
            return Ok(());
        }

        if let Some(callback_id) = schedule.callback_id.take() {
            EventLoop::cancel(&callback_id);
        }

        schedule.interval = Some(interval);
        // Held weakly by the event loop, so that a TUI dropped without being
        // stopped is not kept by its ticks.
        let ticker = Rc::downgrade(&self.schedule);
        drop(schedule);
        let callback_id = EventLoop::repeat(interval, move |callback_id| {
            tick(&ticker, callback_id);
            Ok(())
        })?;
        self.schedule.borrow_mut().callback_id = Some(callback_id);

        Ok(())
    }
}

impl Drop for AdaptativeTicker {
    fn drop(&mut self) {
        if let Some(callback_id) = self.schedule.borrow_mut().callback_id.take() {
            EventLoop::cancel(&callback_id);
        }
    }
}

/// The repeat callback's body.
fn tick(ticker: &Weak<RefCell<Schedule>>, callback_id: &str) {
    let schedule = ticker.upgrade();
    let runtime = schedule
        .as_ref()
        .map(|schedule| Rc::clone(&schedule.borrow().runtime));
    let Some(runtime) = runtime.filter(|runtime| runtime.borrow().is_running()) else {
        EventLoop::cancel(callback_id);

        if let Some(schedule) = schedule {
            let mut schedule = schedule.borrow_mut();
            if schedule.callback_id.as_deref() == Some(callback_id) {
                schedule.callback_id = None;
                schedule.interval = None;
            }
        }

        return;
    };

    runtime.borrow_mut().tick();
}

/// PHP's `min()` of two floats: the first when they compare equal.
fn php_min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

/// PHP's `max()` of two floats: the first when they compare equal.
fn php_max(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}
