//! A trigger as a PHP value (`$trigger` passed to a normalizer).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Value};

use super::trigger_interface::Trigger;

/// `TriggerInterface::class`.
pub const TRIGGER_INTERFACE: &str = "Symfony\\Component\\Scheduler\\Trigger\\TriggerInterface";

/// A [`Trigger`] as a PHP object: its class, `__toString()` and
/// `instanceof TriggerInterface`. Its properties are those of
/// [`TriggerInterface::properties`](super::TriggerInterface::properties).
#[derive(Debug, Clone)]
pub struct TriggerObject(pub Trigger);

impl TriggerObject {
    /// The trigger as a [`Value`].
    pub fn value(trigger: Trigger) -> Value {
        Value::Object(Arc::new(Self(trigger)) as Object)
    }

    /// `$value instanceof TriggerInterface`, as the trigger.
    pub fn of(value: &Value) -> Option<&Trigger> {
        match value {
            Value::Object(object) => object.downcast_ref::<Self>().map(|object| &object.0),
            _ => None,
        }
    }
}

impl PhpObject for TriggerObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0.to_php_string()))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\') == TRIGGER_INTERFACE
    }
}
