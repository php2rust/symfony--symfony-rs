//! Port of Symfony\Component\DependencyInjection\Attribute\AsTagDecorator.php:
//! declares a class as a decorator of every service with a tag
//! (`#[AsTagDecorator]`).
//!
//! Upstream: symfony/dependency-injection Attribute/AsTagDecorator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{AS_TAG_DECORATOR, arg, decoration_arguments, object};
use crate::class_metadata::AttributeMetadata;
use crate::exception::Result;

/// The parameters of `AsTagDecorator::__construct()`.
#[derive(Debug, Clone, PartialEq)]
pub struct Arguments {
    /// `string $tag`: the tag of the decorated services.
    pub tag: String,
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
    /// The arguments of a recorded `#[AsTagDecorator(...)]`; `$tag` is
    /// required.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Result<Self> {
        let (tag, priority, on_invalid) = decoration_arguments(attribute, "tag")?;
        Ok(Self {
            tag,
            priority,
            on_invalid,
            within: arg(attribute, 3, "within").unwrap_or_default(),
            around: arg(attribute, 4, "around").unwrap_or_default(),
        })
    }
}

/// `new AsTagDecorator(...)`.
pub fn new(arguments: &Arguments) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("tag", Value::from(arguments.tag.as_str()));
    properties.insert(
        "priority",
        arguments.priority.map_or(Value::Null, Value::Int),
    );
    properties.insert("onInvalid", Value::Int(arguments.on_invalid));
    properties.insert("within", arguments.within.clone());
    properties.insert("around", arguments.around.clone());
    object(AS_TAG_DECORATOR, properties)
}
