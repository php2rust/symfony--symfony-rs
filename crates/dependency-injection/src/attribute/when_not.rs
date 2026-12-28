//! Port of Symfony\Component\DependencyInjection\Attribute\WhenNot.php:
//! registers a class in every environment but one (`#[WhenNot]`).
//!
//! Upstream: symfony/dependency-injection Attribute/WhenNot.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{WHEN_NOT, coerced_string_arg, object};
use crate::class_metadata::AttributeMetadata;

/// `string $env`: the environment of a recorded `#[WhenNot(...)]`,
/// `None` when absent.
pub fn env(attribute: &AttributeMetadata) -> Option<String> {
    coerced_string_arg(attribute, 0, "env")
}

/// `new WhenNot($env)`.
pub fn new(env: &str) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("env", Value::from(env));
    object(WHEN_NOT, properties)
}
