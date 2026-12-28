//! Port of Symfony\Component\DependencyInjection\Attribute\Autoconfigure.php:
//! the `_instanceof` configuration a class gives itself
//! (`#[Autoconfigure]`).
//!
//! Upstream: symfony/dependency-injection Attribute/Autoconfigure.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{AUTOCONFIGURE, arg, object};
use crate::class_metadata::AttributeMetadata;

/// `Autoconfigure::__construct()`'s parameters, in order: also the
/// object's properties.
pub const PARAMETERS: [&str; 12] = [
    "tags",
    "calls",
    "bind",
    "lazy",
    "public",
    "shared",
    "autowire",
    "properties",
    "configurator",
    "constructor",
    "resourceTags",
    "factory",
];

/// The parameters of `Autoconfigure::__construct()`, each `None` when
/// not given (its default is `null`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arguments {
    /// `?array $tags`.
    pub tags: Option<Value>,
    /// `?array $calls`.
    pub calls: Option<Value>,
    /// `?array $bind`.
    pub bind: Option<Value>,
    /// `bool|string|null $lazy`.
    pub lazy: Option<Value>,
    /// `?bool $public`.
    pub public: Option<Value>,
    /// `?bool $shared`.
    pub shared: Option<Value>,
    /// `?bool $autowire`.
    pub autowire: Option<Value>,
    /// `?array $properties`.
    pub properties: Option<Value>,
    /// `array|string|null $configurator`.
    pub configurator: Option<Value>,
    /// `?string $constructor`.
    pub constructor: Option<Value>,
    /// `?array $resourceTags`.
    pub resource_tags: Option<Value>,
    /// `array|string|null $factory`.
    pub factory: Option<Value>,
}

impl Arguments {
    /// The arguments of a recorded `#[Autoconfigure(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        Self {
            tags: arg(attribute, 0, "tags"),
            calls: arg(attribute, 1, "calls"),
            bind: arg(attribute, 2, "bind"),
            lazy: arg(attribute, 3, "lazy"),
            public: arg(attribute, 4, "public"),
            shared: arg(attribute, 5, "shared"),
            autowire: arg(attribute, 6, "autowire"),
            properties: arg(attribute, 7, "properties"),
            configurator: arg(attribute, 8, "configurator"),
            constructor: arg(attribute, 9, "constructor"),
            resource_tags: arg(attribute, 10, "resourceTags"),
            factory: arg(attribute, 11, "factory"),
        }
    }

    /// The values in the order of [`PARAMETERS`].
    fn values(&self) -> [&Option<Value>; 12] {
        [
            &self.tags,
            &self.calls,
            &self.bind,
            &self.lazy,
            &self.public,
            &self.shared,
            &self.autowire,
            &self.properties,
            &self.configurator,
            &self.constructor,
            &self.resource_tags,
            &self.factory,
        ]
    }
}

/// The properties `Autoconfigure::__construct()` sets.
pub(crate) fn properties(arguments: &Arguments) -> PhpArray {
    let mut properties = PhpArray::new();
    for (name, value) in PARAMETERS.into_iter().zip(arguments.values()) {
        properties.insert(name, value.clone().unwrap_or_default());
    }
    properties
}

/// `new Autoconfigure(...)`.
pub fn new(arguments: &Arguments) -> Value {
    object(AUTOCONFIGURE, properties(arguments))
}

/// `[[$name ?? 0 => $attributes]]`: the one tag of `#[AutoconfigureTag]`
/// and `#[AutoconfigureResourceTag]`.
pub(crate) fn single_tag(name: Option<&Value>, attributes: Value) -> Value {
    let mut tag = PhpArray::new();
    match name.and_then(Value::to_php_string) {
        Some(name) => tag.insert(
            php2rs_compatibility_tools::value::array::Key::from(name),
            attributes,
        ),
        None => tag.insert(0, attributes),
    }
    Value::Array(PhpArray::list([Value::Array(tag)]))
}
