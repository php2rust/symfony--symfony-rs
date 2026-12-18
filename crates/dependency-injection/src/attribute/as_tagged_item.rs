//! Port of Symfony\Component\DependencyInjection\Attribute\AsTaggedItem.php:
//! gives the index and priority of a service in tagged iterators and
//! locators (`#[AsTaggedItem]`).
//!
//! Upstream: symfony/dependency-injection Attribute/AsTaggedItem.php

use php_value::{PhpArray, Value};

use super::{AS_TAGGED_ITEM, arg, object};
use crate::class_metadata::AttributeMetadata;

/// The parameters of `AsTaggedItem::__construct()`, as the attribute
/// gives them (`null` when absent).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arguments {
    /// `?string $index = null`.
    pub index: Value,
    /// `?int $priority = null`.
    pub priority: Value,
}

impl Arguments {
    /// The arguments of a recorded `#[AsTaggedItem(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        Self {
            index: arg(attribute, 0, "index").unwrap_or_default(),
            priority: arg(attribute, 1, "priority").unwrap_or_default(),
        }
    }
}

/// `new AsTaggedItem(...)`.
pub fn new(arguments: &Arguments) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("index", arguments.index.clone());
    properties.insert("priority", arguments.priority.clone());
    object(AS_TAGGED_ITEM, properties)
}
