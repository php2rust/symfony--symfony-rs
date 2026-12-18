//! `Symfony\Component\Tui\Event\ChangeEvent`: dispatched when a widget's
//! value changes.
//!
//! Upstream: symfony/tui Event/ChangeEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::php::trim;
use crate::widget::WidgetRef;

/// `ChangeEvent`.
#[derive(Clone)]
pub struct ChangeEvent {
    base: AbstractEvent,
    value: Vec<u8>,
}

impl ChangeEvent {
    /// `new ChangeEvent($target, $value)`.
    #[must_use]
    pub fn new(target: WidgetRef, value: impl Into<Vec<u8>>) -> Self {
        Self {
            base: AbstractEvent::new(target),
            value: value.into(),
        }
    }

    /// `getValue()`.
    #[must_use]
    pub fn get_value(&self) -> &[u8] {
        &self.value
    }

    /// `isBlank()`: whether the value is empty after `trim()`.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        trim(&self.value).is_empty()
    }
}

widget_event!(ChangeEvent, "Symfony\\Component\\Tui\\Event\\ChangeEvent");
