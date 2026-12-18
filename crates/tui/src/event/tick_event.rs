//! `Symfony\Component\Tui\Event\TickEvent`: dispatched on each tick of the
//! main loop.
//!
//! Unlike widget events, tick is a global application event with no
//! associated widget target.
//!
//! Upstream: symfony/tui Event/TickEvent.php

use symfony_event_dispatcher_contracts::EventObject;

/// `TickEvent`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TickEvent {
    delta_time: f64,
    busy_hint: Option<bool>,
}

impl TickEvent {
    /// The PHP class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Event\\TickEvent";

    /// `new TickEvent($deltaTime)`; `TickEvent::default()` is
    /// `new TickEvent()`, with no time elapsed.
    #[must_use]
    pub fn new(delta_time: f64) -> Self {
        Self {
            delta_time,
            busy_hint: None,
        }
    }

    /// Time elapsed (in seconds) since the previous tick callback.
    #[must_use]
    pub fn get_delta_time(&self) -> f64 {
        self.delta_time
    }

    /// `setBusy($busy)`; upstream defaults `$busy` to true.
    pub fn set_busy(&mut self, busy: bool) {
        self.busy_hint = Some(busy);
    }

    /// `hasBusyHint()`.
    #[must_use]
    pub fn has_busy_hint(&self) -> bool {
        self.busy_hint.is_some()
    }

    /// `isBusy()`.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.busy_hint == Some(true)
    }
}

impl super::EventClass for TickEvent {
    const CLASS: &'static str = Self::CLASS;
}

impl EventObject for TickEvent {
    fn class(&self) -> &'static str {
        Self::CLASS
    }
}
