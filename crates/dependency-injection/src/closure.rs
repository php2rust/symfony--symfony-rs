//! The `\Closure` a compiled container gives for a service closure
//! (`fn () => $container->services['foo'] ?? $container->getFooService()`,
//! `PhpDumper`'s `ServiceClosureArgument`): a Rust function of PHP values
//! whose exceptions are kept, as errors, for the caller.
//!
//! A ported class that receives a service closure downcasts the value to
//! [`Closure`] and calls [`Closure::invoke`].
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php_value::value::PhpObject;
use php_value::{PhpArray, Value};

use crate::exception::Result;
use crate::object::downcast;

type Function = dyn Fn(&[Value]) -> Result<Value> + Send + Sync;

/// A PHP `\Closure` that may throw. Copies of its value are the same
/// closure.
#[derive(Clone)]
pub struct Closure(Arc<Function>);

impl fmt::Debug for Closure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Closure")
    }
}

impl Closure {
    /// `\Closure::class`.
    pub const CLASS: &'static str = "Closure";

    pub fn new(f: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    /// The closure as a value.
    pub fn object(f: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static) -> Value {
        Value::new_object(Self::new(f))
    }

    /// `$closure(...$arguments)`.
    pub fn invoke(&self, arguments: &[Value]) -> Result<Value> {
        (self.0)(arguments)
    }

    /// The closure a value holds, if it is one.
    pub fn from_value(value: &Value) -> Option<&Self> {
        downcast::<Self>(value)
    }
}

impl PhpObject for Closure {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}
