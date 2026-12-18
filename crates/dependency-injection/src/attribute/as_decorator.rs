//! Port of Symfony\Component\DependencyInjection\Attribute\AsDecorator.php:
//! declares a class as a decorator of a service (`#[AsDecorator]`).
//!
//! Upstream: symfony/dependency-injection Attribute/AsDecorator.php

use php_value::{PhpArray, Value};

use super::{AS_DECORATOR, decoration_arguments, object};
use crate::class_metadata::AttributeMetadata;
use crate::exception::Result;

/// The parameters of `AsDecorator::__construct()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arguments {
    /// `string $decorates`: the id of the decorated service.
    pub decorates: String,
    /// `int $priority = 0`.
    pub priority: i64,
    /// `int $onInvalid = ContainerInterface::EXCEPTION_ON_INVALID_REFERENCE`.
    pub on_invalid: i64,
}

impl Arguments {
    /// The arguments of a recorded `#[AsDecorator(...)]`; `$decorates`
    /// is required.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Result<Self> {
        let (decorates, priority, on_invalid) = decoration_arguments(attribute, "decorates")?;
        Ok(Self {
            decorates,
            priority,
            on_invalid,
        })
    }
}

/// `new AsDecorator(...)`.
pub fn new(arguments: &Arguments) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("decorates", Value::from(arguments.decorates.as_str()));
    properties.insert("priority", Value::Int(arguments.priority));
    properties.insert("onInvalid", Value::Int(arguments.on_invalid));
    object(AS_DECORATOR, properties)
}
