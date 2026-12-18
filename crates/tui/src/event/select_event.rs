//! `Symfony\Component\Tui\Event\SelectEvent`: dispatched when an item of
//! a select list is confirmed.
//!
//! Upstream: symfony/tui Event/SelectEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::{SelectItem, WidgetRef};

/// `SelectEvent`.
pub struct SelectEvent {
    base: AbstractEvent,
    item: SelectItem,
}

impl SelectEvent {
    /// `new SelectEvent($target, $item)`.
    #[must_use]
    pub fn new(target: WidgetRef, item: SelectItem) -> Self {
        Self {
            base: AbstractEvent::new(target),
            item,
        }
    }

    /// `getItem()`.
    #[must_use]
    pub const fn get_item(&self) -> &SelectItem {
        &self.item
    }

    /// `getValue()`.
    #[must_use]
    pub fn get_value(&self) -> &[u8] {
        &self.item.value
    }

    /// `getLabel()`.
    #[must_use]
    pub fn get_label(&self) -> &[u8] {
        &self.item.label
    }

    /// `getDescription()`.
    #[must_use]
    pub fn get_description(&self) -> Option<&[u8]> {
        self.item.description.as_deref()
    }
}

widget_event!(SelectEvent, "Symfony\\Component\\Tui\\Event\\SelectEvent");
