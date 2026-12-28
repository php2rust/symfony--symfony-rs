//! Port of Symfony\Component\DependencyInjection\Attribute\AsAlias.php:
//! declares a class as the target of an alias (`#[AsAlias]`).
//!
//! Upstream: symfony/dependency-injection Attribute/AsAlias.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{AS_ALIAS, arg, coerced_string_arg, object};
use crate::class_metadata::AttributeMetadata;

/// The parameters of `AsAlias::__construct()`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Arguments {
    /// `?string $id = null`: the alias name; `null` takes the class's
    /// only interface.
    pub id: Option<String>,
    /// `bool $public = false`.
    pub public: bool,
    /// `string|array $when = []`: the environments in which the alias is
    /// registered, as `(array) $when`.
    pub when: Vec<String>,
    /// `?string $target = null`: the argument name of a targeted alias.
    pub target: Option<String>,
}

impl Arguments {
    /// The arguments of a recorded `#[AsAlias(...)]`.
    pub fn from_attribute(attribute: &AttributeMetadata) -> Self {
        let when = match arg(attribute, 2, "when") {
            Some(Value::Array(a)) => a
                .values()
                .map(|v| {
                    v.to_php_string()
                        .map_or_default(|s| s.to_string_lossy().into_owned())
                })
                .collect(),
            Some(Value::String(s)) => vec![s.to_string_lossy().into_owned()],
            _ => Vec::new(),
        };
        Self {
            id: coerced_string_arg(attribute, 0, "id"),
            public: arg(attribute, 1, "public").is_some_and(|v| v.is_truthy()),
            when,
            target: coerced_string_arg(attribute, 3, "target"),
        }
    }
}

/// `new AsAlias(...)`.
pub fn new(arguments: &Arguments) -> Value {
    let mut properties = PhpArray::new();
    properties.insert(
        "when",
        Value::Array(PhpArray::list(
            arguments.when.iter().map(|e| Value::from(e.as_str())),
        )),
    );
    properties.insert(
        "id",
        arguments.id.as_deref().map_or(Value::Null, Value::from),
    );
    properties.insert("public", Value::Bool(arguments.public));
    properties.insert(
        "target",
        arguments.target.as_deref().map_or(Value::Null, Value::from),
    );
    object(AS_ALIAS, properties)
}
