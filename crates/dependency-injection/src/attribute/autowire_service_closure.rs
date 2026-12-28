//! Port of Symfony\Component\DependencyInjection\Attribute\AutowireServiceClosure.php:
//! wraps a service in a closure that returns it.
//!
//! Upstream: symfony/dependency-injection Attribute/AutowireServiceClosure.php

use php2rs_compatibility_tools::value::Value;

use super::AUTOWIRE_SERVICE_CLOSURE;
use super::autowire::with_value;
use crate::argument::ServiceClosureArgument;
use crate::reference::Reference;

/// `new AutowireServiceClosure($service)`.
pub fn new(service: &str) -> Value {
    let value = ServiceClosureArgument::new(Value::from(Reference::new(service))).to_value();
    with_value(AUTOWIRE_SERVICE_CLOSURE, value, Value::Bool(false))
}
