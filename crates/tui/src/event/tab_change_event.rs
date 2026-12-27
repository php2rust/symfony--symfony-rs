//! `Symfony\Component\Tui\Event\TabChangeEvent`: dispatched when the
//! active tab of a `TabsWidget` changes.
//!
//! Upstream: symfony/tui Event/TabChangeEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::WidgetRef;

/// `TabChangeEvent`.
#[derive(Clone)]
pub struct TabChangeEvent {
    base: AbstractEvent,
    previous_index: i64,
    index: i64,
    previous_id: String,
    id: String,
}

impl TabChangeEvent {
    /// `new TabChangeEvent($target, $previousIndex, $index, $previousId, $id)`.
    #[must_use]
    pub fn new(
        target: WidgetRef,
        previous_index: i64,
        index: i64,
        previous_id: String,
        id: String,
    ) -> Self {
        Self {
            base: AbstractEvent::new(target),
            previous_index,
            index,
            previous_id,
            id,
        }
    }

    /// `getPreviousIndex()`.
    #[must_use]
    pub const fn get_previous_index(&self) -> i64 {
        self.previous_index
    }

    /// `getIndex()`.
    #[must_use]
    pub const fn get_index(&self) -> i64 {
        self.index
    }

    /// `getPreviousId()`.
    #[must_use]
    pub fn get_previous_id(&self) -> &str {
        &self.previous_id
    }

    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.id
    }
}

widget_event!(
    TabChangeEvent,
    "Symfony\\Component\\Tui\\Event\\TabChangeEvent"
);
