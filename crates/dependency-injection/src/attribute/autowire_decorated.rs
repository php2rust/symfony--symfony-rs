//! Port of Symfony\Component\DependencyInjection\Attribute\AutowireDecorated.php:
//! autowires the inner object of a decorating service.
//!
//! Upstream: symfony/dependency-injection Attribute/AutowireDecorated.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::{AUTOWIRE_DECORATED, object};

/// `new AutowireDecorated()`.
pub fn new() -> Value {
    object(AUTOWIRE_DECORATED, PhpArray::new())
}
