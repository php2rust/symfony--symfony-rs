//! Port of Symfony\Component\DependencyInjection\Attribute\AsCallable.php:
//! exposes a public method of a service as a service of its own.
//!
//! Upstream: symfony/dependency-injection Attribute/AsCallable.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{AS_CALLABLE, arg, object, string_arg};
use crate::class_metadata::AttributeMetadata;

/// The parameters of `AsCallable::__construct()`.
#[derive(Debug, Clone, PartialEq)]
pub struct Arguments {
    /// `array $tags`: the tags of the service. The attributes of a tag may
    /// be a closure or a `[class-string, method]` callable that computes
    /// them from the class that declares the method.
    pub tags: Value,
    /// `?string $id`: `<service id>::<method>` when `None`.
    pub id: Option<String>,
    /// `bool|string $lazy = true`: whether the service of the method is
    /// created at the first call, or the one-method interface to
    /// implement in place of a `\Closure`.
    pub lazy: Value,
    /// `?string $target`: the name of the autowiring alias.
    pub target: Option<String>,
}

impl Default for Arguments {
    fn default() -> Self {
        Self {
            tags: Value::Array(PhpArray::new()),
            id: None,
            lazy: Value::Bool(true),
            target: None,
        }
    }
}

impl Arguments {
    /// The arguments of a recorded `#[AsCallable(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        Self {
            tags: arg(attribute, 0, "tags").unwrap_or(Value::Array(PhpArray::new())),
            id: string_arg(attribute, 1, "id"),
            lazy: arg(attribute, 2, "lazy").unwrap_or(Value::Bool(true)),
            target: string_arg(attribute, 3, "target"),
        }
    }
}

/// `new AsCallable(...)`.
pub fn new(arguments: &Arguments) -> Value {
    let text = |s: &Option<String>| s.as_deref().map_or(Value::Null, Value::from);
    let mut properties = PhpArray::new();
    properties.insert("tags", arguments.tags.clone());
    properties.insert("id", text(&arguments.id));
    properties.insert("lazy", arguments.lazy.clone());
    properties.insert("target", text(&arguments.target));
    object(AS_CALLABLE, properties)
}
