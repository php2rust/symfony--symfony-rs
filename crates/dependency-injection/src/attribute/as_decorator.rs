//! Port of Symfony\Component\DependencyInjection\Attribute\AsDecorator.php:
//! declares a class as a decorator of a service (`#[AsDecorator]`).
//!
//! Upstream: symfony/dependency-injection Attribute/AsDecorator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{AS_DECORATOR, arg, decoration_arguments, object};
use crate::class_metadata::AttributeMetadata;
use crate::exception::Result;

/// The parameters of `AsDecorator::__construct()`.
#[derive(Debug, Clone, PartialEq)]
pub struct Arguments {
    /// `string $decorates`: the id of the decorated service.
    pub decorates: String,
    /// `?int $priority = null`: `null` lets `within` and `around` decide.
    pub priority: Option<i64>,
    /// `int $onInvalid = ContainerInterface::EXCEPTION_ON_INVALID_REFERENCE`.
    pub on_invalid: i64,
    /// `string|array|null $within = null`: the decorators that wrap this
    /// one, as service ids or classes.
    pub within: Value,
    /// `string|array|null $around = null`: the decorators that this one
    /// wraps, as service ids or classes.
    pub around: Value,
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
            within: arg(attribute, 3, "within").unwrap_or_default(),
            around: arg(attribute, 4, "around").unwrap_or_default(),
        })
    }
}

/// `new AsDecorator(...)`.
pub fn new(arguments: &Arguments) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("decorates", Value::from(arguments.decorates.as_str()));
    properties.insert(
        "priority",
        arguments.priority.map_or(Value::Null, Value::Int),
    );
    properties.insert("onInvalid", Value::Int(arguments.on_invalid));
    properties.insert("within", arguments.within.clone());
    properties.insert("around", arguments.around.clone());
    object(AS_DECORATOR, properties)
}
