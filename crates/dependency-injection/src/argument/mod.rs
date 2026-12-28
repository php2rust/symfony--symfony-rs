//! Port of Symfony\Component\DependencyInjection\Argument\ArgumentInterface.php:
//! the argument objects whose values compiler passes read and replace.
//!
//! `LazyClosure` is [`LazyClosure`]. `EnvClosure` is [`EnvClosure`]. `RewindableGenerator` is
//! [`rewindable_generator`]; `Argument\ServiceLocator` is in
//! [`crate::service_locator`].
//!
//! Upstream: symfony/dependency-injection Argument/ArgumentInterface.php

mod abstract_argument;
mod bound_argument;
mod env_closure;
mod env_closure_argument;
mod iterator_argument;
pub mod lazy_closure;
mod lazy_proxy_argument;
pub mod rewindable_generator;
mod service_closure_argument;
mod service_locator_argument;
mod tagged_class_map_argument;

pub use abstract_argument::AbstractArgument;
pub use bound_argument::{BoundArgument, DEFAULTS_BINDING, INSTANCEOF_BINDING, SERVICE_BINDING};
pub use env_closure::EnvClosure;
pub use env_closure_argument::EnvClosureArgument;
pub(crate) use iterator_argument::last_segment;
pub use iterator_argument::{IteratorArgument, TaggedData};
pub use lazy_closure::LazyClosure;
pub use lazy_proxy_argument::LazyProxyArgument;
use php2rs_compatibility_tools::value::{PhpArray, Value};
pub use rewindable_generator::RewindableGenerator;
pub use service_closure_argument::ServiceClosureArgument;
pub use service_locator_argument::ServiceLocatorArgument;
pub use tagged_class_map_argument::TaggedClassMapArgument;

use crate::exception::Result;

/// A value that implements `ArgumentInterface`.
#[derive(Debug, Clone)]
pub enum Argument {
    Bound(BoundArgument),
    EnvClosure(EnvClosureArgument),
    /// `IteratorArgument` and `TaggedIteratorArgument`.
    Iterator(IteratorArgument),
    LazyProxy(LazyProxyArgument),
    ServiceClosure(ServiceClosureArgument),
    ServiceLocator(ServiceLocatorArgument),
    TaggedClassMap(TaggedClassMapArgument),
}

impl Argument {
    /// The argument, when `value instanceof ArgumentInterface`.
    pub fn from_value(value: &Value) -> Option<Self> {
        if let Some(a) = IteratorArgument::from_value(value) {
            return Some(Self::Iterator(a));
        }
        if let Some(a) = ServiceClosureArgument::from_value(value) {
            return Some(Self::ServiceClosure(a));
        }
        if let Some(a) = ServiceLocatorArgument::from_value(value) {
            return Some(Self::ServiceLocator(a));
        }
        if let Some(a) = LazyProxyArgument::from_value(value) {
            return Some(Self::LazyProxy(a));
        }
        if let Some(a) = TaggedClassMapArgument::from_value(value) {
            return Some(Self::TaggedClassMap(a));
        }
        if let Some(a) = BoundArgument::from_value(value) {
            return Some(Self::Bound(a));
        }
        EnvClosureArgument::from_value(value).map(|a| Self::EnvClosure(a.clone()))
    }

    /// `getValues()`.
    pub fn values(&self) -> PhpArray {
        match self {
            Self::Bound(a) => a.values(),
            Self::EnvClosure(a) => a.values(),
            Self::Iterator(a) => a.values(),
            Self::ServiceClosure(a) => a.values(),
            Self::ServiceLocator(a) => a.values(),
            Self::LazyProxy(a) => a.values(),
            Self::TaggedClassMap(a) => a.values(),
        }
    }

    /// `setValues($values)`.
    pub fn set_values(&self, values: PhpArray) -> Result<()> {
        match self {
            Self::Bound(a) => a.set_values(&values),
            Self::EnvClosure(a) => a.set_values(&values)?,
            Self::Iterator(a) => a.set_values(values),
            Self::ServiceClosure(a) => a.set_values(values)?,
            Self::ServiceLocator(a) => a.set_values(values),
            Self::LazyProxy(a) => a.set_values(&values)?,
            Self::TaggedClassMap(a) => a.set_values(values),
        }
        Ok(())
    }

    pub fn to_value(&self) -> Value {
        match self {
            Self::Bound(a) => a.to_value(),
            Self::EnvClosure(a) => Value::from(a.clone()),
            Self::Iterator(a) => a.to_value(),
            Self::ServiceClosure(a) => a.to_value(),
            Self::ServiceLocator(a) => a.to_value(),
            Self::LazyProxy(a) => a.to_value(),
            Self::TaggedClassMap(a) => a.to_value(),
        }
    }
}
