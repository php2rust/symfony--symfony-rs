//! Port of Symfony\Component\DependencyInjection\Attribute\Exclude.php:
//! keeps a class out of resource loading (`#[Exclude]`).
//!
//! Upstream: symfony/dependency-injection Attribute/Exclude.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{EXCLUDE, object};

/// `new Exclude()`.
pub fn new() -> Value {
    object(EXCLUDE, PhpArray::new())
}
