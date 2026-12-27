//! `Symfony\Component\Tui\Event\CollapseEvent`: dispatched when a
//! `CollapsibleWidget` is collapsed.
//!
//! Upstream: symfony/tui Event/CollapseEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::WidgetRef;

/// `CollapseEvent`.
#[derive(Clone)]
pub struct CollapseEvent {
    base: AbstractEvent,
}

impl CollapseEvent {
    /// `new CollapseEvent($target)`.
    #[must_use]
    pub fn new(target: WidgetRef) -> Self {
        Self {
            base: AbstractEvent::new(target),
        }
    }
}

widget_event!(
    CollapseEvent,
    "Symfony\\Component\\Tui\\Event\\CollapseEvent"
);
