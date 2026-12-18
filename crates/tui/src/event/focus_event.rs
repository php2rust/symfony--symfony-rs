//! `Symfony\Component\Tui\Event\FocusEvent`: dispatched when a widget
//! receives focus.
//!
//! Upstream: symfony/tui Event/FocusEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::WidgetRef;

/// `FocusEvent`.
#[derive(Clone)]
pub struct FocusEvent {
    base: AbstractEvent,
    previous: Option<WidgetRef>,
}

impl FocusEvent {
    /// `new FocusEvent($target, $previous)`: the focused widget and the
    /// focusable widget that had the focus before, if any.
    #[must_use]
    pub fn new(target: WidgetRef, previous: Option<WidgetRef>) -> Self {
        Self {
            base: AbstractEvent::new(target),
            previous,
        }
    }

    /// `getPrevious()`.
    #[must_use]
    pub const fn get_previous(&self) -> Option<&WidgetRef> {
        self.previous.as_ref()
    }
}

widget_event!(FocusEvent, "Symfony\\Component\\Tui\\Event\\FocusEvent");
