//! `Symfony\Component\Tui\Event\QuitEvent`: dispatched when the user asks
//! a widget to quit.
//!
//! Upstream: symfony/tui Event/QuitEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::WidgetRef;

/// `QuitEvent`.
#[derive(Clone)]
pub struct QuitEvent {
    base: AbstractEvent,
}

impl QuitEvent {
    /// `new QuitEvent($target)`.
    #[must_use]
    pub fn new(target: WidgetRef) -> Self {
        Self {
            base: AbstractEvent::new(target),
        }
    }
}

widget_event!(QuitEvent, "Symfony\\Component\\Tui\\Event\\QuitEvent");
