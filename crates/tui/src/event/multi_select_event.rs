//! `Symfony\Component\Tui\Event\MultiSelectEvent`: dispatched when items
//! are selected in a multi-select list.
//!
//! Upstream: symfony/tui Event/MultiSelectEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::{SelectItem, WidgetRef};

/// `MultiSelectEvent`.
#[derive(Clone)]
pub struct MultiSelectEvent {
    base: AbstractEvent,
    items: Vec<SelectItem>,
}

impl MultiSelectEvent {
    /// `new MultiSelectEvent($target, $items)`.
    #[must_use]
    pub fn new(target: WidgetRef, items: Vec<SelectItem>) -> Self {
        Self {
            base: AbstractEvent::new(target),
            items,
        }
    }

    /// `getItems()`: the full selected items.
    #[must_use]
    pub fn get_items(&self) -> &[SelectItem] {
        &self.items
    }

    /// `getValues()`: the values of the selected items.
    #[must_use]
    pub fn get_values(&self) -> Vec<&[u8]> {
        self.items
            .iter()
            .map(|item| item.value.as_slice())
            .collect()
    }

    /// `isEmpty()`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

widget_event!(
    MultiSelectEvent,
    "Symfony\\Component\\Tui\\Event\\MultiSelectEvent"
);
