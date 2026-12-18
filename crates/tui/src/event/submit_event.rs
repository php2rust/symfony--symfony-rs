//! `Symfony\Component\Tui\Event\SubmitEvent`: dispatched when a widget's
//! value is submitted.
//!
//! Upstream: symfony/tui Event/SubmitEvent.php

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::php::trim;
use crate::widget::WidgetRef;

/// `SubmitEvent`.
#[derive(Clone)]
pub struct SubmitEvent {
    base: AbstractEvent,
    value: Vec<u8>,
}

impl SubmitEvent {
    /// `new SubmitEvent($target, $value)`.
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

widget_event!(SubmitEvent, "Symfony\\Component\\Tui\\Event\\SubmitEvent");
