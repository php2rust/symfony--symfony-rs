//! `Symfony\Component\Tui\Widget\ScheduledTickTrait`: a repeating tick
//! a widget schedules on its TUI, kept across detach and attach.
//!
//! Upstream's trait calls the widget's `resolveScheduledTickContext()` and
//! `onScheduledTick()`; here the widget passes its context and its tick
//! callback in.
//!
//! Upstream: symfony/tui Widget/ScheduledTickTrait.php
#![expect(
    clippy::disallowed_types,
    reason = "the context is shared by the widgets, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::WidgetContext;
use crate::{Exception, Result};

/// `ScheduledTickTrait`.
#[derive(Debug, Default)]
pub struct ScheduledTickTrait {
    scheduled_tick_id: RefCell<Option<String>>,
    scheduled_tick_interval: Cell<Option<f64>>,
}

impl ScheduledTickTrait {
    /// `startScheduledTick()`: a tick every `interval_seconds` on the
    /// context's TUI; without a context, the interval is kept for
    /// [`resume_scheduled_tick()`](Self::resume_scheduled_tick).
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an interval that is not positive.
    pub fn start_scheduled_tick(
        &self,
        interval_seconds: f64,
        context: Option<&Rc<WidgetContext>>,
        on_scheduled_tick: impl FnMut() + 'static,
    ) -> Result<()> {
        if interval_seconds <= 0.0 {
            // sprintf('%d') of a float: the integer part.
            #[expect(
                clippy::cast_possible_truncation,
                reason = "PHP's %d truncates the float, saturating as the cast"
            )]
            let integer = interval_seconds.trunc() as i64;
            return Err(Exception::InvalidArgument(format!(
                "Interval must be greater than 0, got {integer}."
            )));
        }

        if self.scheduled_tick_id.borrow().is_some()
            && let Some(interval) = self.scheduled_tick_interval.get()
            && (interval - interval_seconds).abs() < 0.000_001
        {
            return Ok(());
        }

        self.stop_scheduled_tick(context);
        self.scheduled_tick_interval.set(Some(interval_seconds));

        let Some(context) = context else {
            return Ok(());
        };

        let id = context.schedule_tick(on_scheduled_tick, interval_seconds)?;
        self.scheduled_tick_id.replace(Some(id));

        Ok(())
    }

    /// `resumeScheduledTick()`: start again at the last interval, if any.
    ///
    /// # Errors
    ///
    /// None for an interval [`start_scheduled_tick()`](Self::start_scheduled_tick)
    /// accepted.
    pub fn resume_scheduled_tick(
        &self,
        context: Option<&Rc<WidgetContext>>,
        on_scheduled_tick: impl FnMut() + 'static,
    ) -> Result<()> {
        let Some(interval) = self.scheduled_tick_interval.get() else {
            return Ok(());
        };

        self.start_scheduled_tick(interval, context, on_scheduled_tick)
    }

    /// `stopScheduledTick()`: cancel the tick, keeping its interval.
    pub fn stop_scheduled_tick(&self, context: Option<&Rc<WidgetContext>>) {
        let Some(id) = self.scheduled_tick_id.take() else {
            return;
        };

        if let Some(context) = context {
            context.cancel_tick(&id);
        }
    }

    /// `clearScheduledTick()`: cancel the tick and forget its interval.
    pub fn clear_scheduled_tick(&self, context: Option<&Rc<WidgetContext>>) {
        self.stop_scheduled_tick(context);
        self.scheduled_tick_interval.set(None);
    }

    /// The scheduled tick's id. Rust only: upstream's tests read the private
    /// `$scheduledTickId` by reflection.
    #[must_use]
    pub fn get_scheduled_tick_id(&self) -> Option<String> {
        self.scheduled_tick_id.borrow().clone()
    }
}
