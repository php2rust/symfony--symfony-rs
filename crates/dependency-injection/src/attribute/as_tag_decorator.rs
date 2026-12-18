//! Port of Symfony\Component\DependencyInjection\Attribute\AsTagDecorator.php:
//! declares a class as a decorator of every service with a tag
//! (`#[AsTagDecorator]`).
//!
//! Upstream: symfony/dependency-injection Attribute/AsTagDecorator.php

use php_value::{PhpArray, Value};

use super::{AS_TAG_DECORATOR, decoration_arguments, object};
use crate::class_metadata::AttributeMetadata;
use crate::exception::Result;

/// The parameters of `AsTagDecorator::__construct()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arguments {
    /// `string $tag`: the tag of the decorated services.
    pub tag: String,
    /// `int $priority = 0`.
    pub priority: i64,
    /// `int $onInvalid = ContainerInterface::EXCEPTION_ON_INVALID_REFERENCE`.
    pub on_invalid: i64,
}

impl Arguments {
    /// The arguments of a recorded `#[AsTagDecorator(...)]`; `$tag` is
    /// required.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Result<Self> {
        let (tag, priority, on_invalid) = decoration_arguments(attribute, "tag")?;
        Ok(Self {
            tag,
            priority,
            on_invalid,
        })
    }
}

/// `new AsTagDecorator(...)`.
pub fn new(arguments: &Arguments) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("tag", Value::from(arguments.tag.as_str()));
    properties.insert("priority", Value::Int(arguments.priority));
    properties.insert("onInvalid", Value::Int(arguments.on_invalid));
    object(AS_TAG_DECORATOR, properties)
}
