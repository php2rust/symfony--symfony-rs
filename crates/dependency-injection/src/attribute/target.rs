//! Port of Symfony\Component\DependencyInjection\Attribute\Target.php:
//! the object `#[Target]` builds. `getParsedName()` and `parseName()`
//! are `compiler::parse_target_name()` and `parsed_name()`.
//!
//! Upstream: symfony/dependency-injection Attribute/Target.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{TARGET, object};

/// `new Target($name)`.
pub fn new(name: Option<&str>) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("name", name.map_or(Value::Null, Value::from));
    object(TARGET, properties)
}
