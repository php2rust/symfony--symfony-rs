//! Port of Symfony\Component\DependencyInjection\Attribute\AsTaggedItem.php:
//! gives the index, the priority and the neighbours of a service in
//! tagged iterators and locators (`#[AsTaggedItem]`).
//!
//! Upstream: symfony/dependency-injection Attribute/AsTaggedItem.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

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
    /// `string|array|null $before = null`: the service ids or classes this
    /// service must be placed before.
    pub before: Value,
    /// `string|array|null $after = null`: the service ids or classes this
    /// service must be placed after.
    pub after: Value,
}

impl Arguments {
    /// The arguments of a recorded `#[AsTaggedItem(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        Self {
            index: arg(attribute, 0, "index").unwrap_or_default(),
            priority: arg(attribute, 1, "priority").unwrap_or_default(),
            before: arg(attribute, 2, "before").unwrap_or_default(),
            after: arg(attribute, 3, "after").unwrap_or_default(),
        }
    }
}

/// `new AsTaggedItem(...)`.
pub fn new(arguments: &Arguments) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("index", arguments.index.clone());
    properties.insert("priority", arguments.priority.clone());
    properties.insert("before", arguments.before.clone());
    properties.insert("after", arguments.after.clone());
    object(AS_TAGGED_ITEM, properties)
}
