//! `Symfony\Component\Tui\Event\CancelEvent`: dispatched when the user
//! cancels a widget.
//!
//! Upstream: symfony/tui Event/CancelEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::WidgetRef;

/// `CancelEvent`.
#[derive(Clone)]
pub struct CancelEvent {
    base: AbstractEvent,
}

impl CancelEvent {
    /// `new CancelEvent($target)`.
    #[must_use]
    pub fn new(target: WidgetRef) -> Self {
        Self {
            base: AbstractEvent::new(target),
        }
    }
}

widget_event!(CancelEvent, "Symfony\\Component\\Tui\\Event\\CancelEvent");
