//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\Section\Field\Fact.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Section/Field/Fact.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

/// `final class Fact`.
#[derive(Debug, Clone, Default)]
pub struct Fact {
    options: PhpArray,
}

impl Fact {
    /// `new Fact()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `name($name)`.
    #[must_use]
    pub fn name(mut self, name: &str) -> Self {
        self.options.insert("name", Value::from(name));
        self
    }

    /// `value($value)`.
    #[must_use]
    pub fn value(mut self, value: &str) -> Self {
        self.options.insert("value", Value::from(value));
        self
    }

    /// `toArray()`.
    #[must_use]
    pub fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
