//! `Symfony\Component\Tui\Event\SelectionToggleEvent`: dispatched when
//! an item is checked or unchecked in a multi-select list.
//!
//! Upstream: symfony/tui Event/SelectionToggleEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::{SelectItem, WidgetRef};

/// `SelectionToggleEvent`.
#[derive(Clone)]
pub struct SelectionToggleEvent {
    base: AbstractEvent,
    item: SelectItem,
    checked: bool,
    selected_items: Vec<SelectItem>,
}

impl SelectionToggleEvent {
    /// `new SelectionToggleEvent($target, $item, $checked, $selectedItems)`.
    #[must_use]
    pub fn new(
        target: WidgetRef,
        item: SelectItem,
        checked: bool,
        selected_items: Vec<SelectItem>,
    ) -> Self {
        Self {
            base: AbstractEvent::new(target),
            item,
            checked,
            selected_items,
        }
    }

    /// `getItem()`: the toggled item.
    #[must_use]
    pub const fn get_item(&self) -> &SelectItem {
        &self.item
    }

    /// `getValue()`: the value of the toggled item.
    #[must_use]
    pub fn get_value(&self) -> &[u8] {
        &self.item.value
    }

    /// `isChecked()`.
    #[must_use]
    pub const fn is_checked(&self) -> bool {
        self.checked
    }

    /// `getSelectedItems()`: the items selected after the toggle.
    #[must_use]
    pub fn get_selected_items(&self) -> &[SelectItem] {
        &self.selected_items
    }
}

widget_event!(
    SelectionToggleEvent,
    "Symfony\\Component\\Tui\\Event\\SelectionToggleEvent"
);
