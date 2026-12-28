//! Port of Symfony\Component\Scheduler\Trigger\SerializedTrigger.php: the
//! description of a trigger that crossed a transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Trigger/SerializedTrigger.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use super::trigger_interface::TriggerInterface;
use crate::exception::{Error, Result};

/// `SerializedTrigger` (final).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerializedTrigger {
    description: String,
}

impl SerializedTrigger {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Trigger\\SerializedTrigger";

    /// `new SerializedTrigger($description)`.
    pub fn new(description: impl Into<String>) -> Self {
        Self {
            description: description.into(),
        }
    }

    /// The name of `$description` in the property table.
    fn description_name() -> PhpString {
        PhpString::from(format!("\0{}\0description", Self::CLASS))
    }

    /// The trigger `unserialize()` rebuilds from its properties.
    pub fn from_properties(properties: &PhpArray) -> Option<Self> {
        match properties.get(&Self::description_name().into())? {
            Value::String(text) => Some(Self::new(text.to_string_lossy())),
            _ => None,
        }
    }
}

impl TriggerInterface for SerializedTrigger {
    fn to_php_string(&self) -> String {
        self.description.clone()
    }

    fn get_next_run_date(&self, _run: &DateTimeImmutable) -> Result<Option<DateTimeImmutable>> {
        Err(Error::logic(
            "Not possible to get next run date from a deserialized trigger.",
        ))
    }

    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            Self::description_name(),
            Value::from(self.description.as_str()),
        );
        properties
    }
}
