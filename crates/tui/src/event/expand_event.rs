//! `Symfony\Component\Tui\Event\ExpandEvent`: dispatched when a
//! `CollapsibleWidget` is expanded.
//!
//! Upstream: symfony/tui Event/ExpandEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::WidgetRef;

/// `ExpandEvent`.
#[derive(Clone)]
pub struct ExpandEvent {
    base: AbstractEvent,
}

impl ExpandEvent {
    /// `new ExpandEvent($target)`.
    #[must_use]
    pub fn new(target: WidgetRef) -> Self {
        Self {
            base: AbstractEvent::new(target),
        }
    }
}

widget_event!(ExpandEvent, "Symfony\\Component\\Tui\\Event\\ExpandEvent");
