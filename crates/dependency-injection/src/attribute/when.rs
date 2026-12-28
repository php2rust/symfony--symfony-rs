//! Port of Symfony\Component\DependencyInjection\Attribute\When.php:
//! registers a class only in an environment (`#[When]`).
//!
//! Upstream: symfony/dependency-injection Attribute/When.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{WHEN, coerced_string_arg, object};
use crate::class_metadata::AttributeMetadata;

/// `string $env`: the environment of a recorded `#[When(...)]`, `None`
/// when absent.
pub fn env(attribute: &AttributeMetadata) -> Option<String> {
    coerced_string_arg(attribute, 0, "env")
}

/// `new When($env)`.
pub fn new(env: &str) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("env", Value::from(env));
    object(WHEN, properties)
}
