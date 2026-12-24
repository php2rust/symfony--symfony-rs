//! Port of Symfony\Contracts\Service\Attribute\Required.php: marks a
//! method or property as a required dependency, which autowiring calls
//! or sets after the constructor.
//!
//! Upstream: symfony/service-contracts Attribute/Required.php

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, Value};

/// `Required::class`.
pub const REQUIRED: &str = "Symfony\\Contracts\\Service\\Attribute\\Required";

/// `#[Required]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Required {
    /// `int $priority = 0`: the order of the method calls when a class
    /// declares several required methods; the higher, the sooner.
    pub priority: i64,
}

impl Required {
    /// `new Required($priority)`.
    pub const fn new(priority: i64) -> Self {
        Self { priority }
    }

    /// The PHP object.
    pub fn to_value(self) -> Value {
        let mut properties = PhpArray::new();
        properties.insert("priority", Value::Int(self.priority));
        Value::new_object(GenericObject::new(REQUIRED, properties))
    }
}
