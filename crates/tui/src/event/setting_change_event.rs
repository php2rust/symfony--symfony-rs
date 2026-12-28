//! `Symfony\Component\Tui\Event\SettingChangeEvent`: dispatched when a
//! setting value changes in a settings list.
//!
//! Upstream: symfony/tui Event/SettingChangeEvent.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOLEAN, filter_var,
};

use super::AbstractEvent;
use super::abstract_event::widget_event;
use crate::widget::WidgetRef;

/// `SettingChangeEvent`.
pub struct SettingChangeEvent {
    base: AbstractEvent,
    id: String,
    value: Vec<u8>,
}

impl SettingChangeEvent {
    /// `new SettingChangeEvent($target, $id, $value)`: the target is the
    /// `SettingsListWidget`.
    #[must_use]
    pub fn new(target: WidgetRef, id: impl Into<String>, value: impl Into<Vec<u8>>) -> Self {
        Self {
            base: AbstractEvent::new(target),
            id: id.into(),
            value: value.into(),
        }
    }

    /// `getId()`: the setting identifier.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.id
    }

    /// `getValue()`: the new setting value.
    #[must_use]
    pub fn get_value(&self) -> &[u8] {
        &self.value
    }

    /// `isEnabled()`: whether the value represents an enabled/truthy state.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.validate_boolean().unwrap_or(false)
    }

    /// `isDisabled()`: whether the value represents a disabled/falsy state.
    #[must_use]
    pub fn is_disabled(&self) -> bool {
        !self.validate_boolean().unwrap_or(true)
    }

    /// `filter_var($this->value, \FILTER_VALIDATE_BOOLEAN,
    /// \FILTER_NULL_ON_FAILURE)`.
    fn validate_boolean(&self) -> Option<bool> {
        let value = Value::String(self.value.as_slice().into());
        match filter_var(
            &value,
            FILTER_VALIDATE_BOOLEAN,
            &Value::Int(FILTER_NULL_ON_FAILURE),
        ) {
            Ok(Value::Bool(boolean)) => Some(boolean),
            _ => None,
        }
    }
}

widget_event!(
    SettingChangeEvent,
    "Symfony\\Component\\Tui\\Event\\SettingChangeEvent"
);
