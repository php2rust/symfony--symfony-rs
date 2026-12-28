//! Port of Symfony\Component\DependencyInjection\Attribute\Lazy.php.
//!
//! Upstream: symfony/dependency-injection Attribute/Lazy.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{LAZY, object};

/// `new Lazy($lazy)`: `bool|string|null $lazy = true`.
pub fn new(lazy: Value) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("lazy", lazy);
    object(LAZY, properties)
}
