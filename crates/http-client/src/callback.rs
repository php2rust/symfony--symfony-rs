//! PHP callables that can throw: a `\Closure` whose Rust function returns
//! a [`Result`].
//!
//! php-value's `Closure` returns a value and cannot throw, but the
//! component's callbacks (`on_progress`, the `buffer` closure, a mock
//! response factory) may throw to abort a request. A [`Callback`] is a
//! `\Closure` object for them; [`call`] calls either kind.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::exception::{Exception, Result};
use crate::http_client_trait::BodyCallback;

/// The function of a [`Callback`].
pub type CallbackFn = dyn Fn(&[Value]) -> Result<Value> + Send + Sync;

/// A `\Closure` that may throw.
#[derive(Clone)]
pub struct Callback(Arc<CallbackFn>);

impl Callback {
    pub fn new(f: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    /// The callback as a PHP value.
    pub fn object(f: impl Fn(&[Value]) -> Result<Value> + Send + Sync + 'static) -> Value {
        Value::new_object(Self::new(f))
    }

    /// `$callback(...$arguments)`.
    ///
    /// # Errors
    ///
    /// What the callback throws.
    pub fn call(&self, arguments: &[Value]) -> Result<Value> {
        (self.0)(arguments)
    }
}

impl fmt::Debug for Callback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Closure")
    }
}

impl PhpObject for Callback {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `is_callable($value)`, for the callables php-value has.
pub fn is_callable(value: &Value) -> bool {
    value.as_object().is_some_and(|o| {
        o.downcast_ref::<Callback>().is_some()
            || o.downcast_ref::<Closure>().is_some()
            || o.downcast_ref::<BodyCallback>().is_some()
    })
}

/// `$value(...$arguments)` for a [`Callback`] or a php-value `Closure`.
///
/// # Errors
///
/// What the callback throws, or PHP's `Error` for a value that is not
/// callable.
pub fn call(value: &Value, arguments: &[Value]) -> Result<Value> {
    if let Some(object) = value.as_object() {
        if let Some(callback) = object.downcast_ref::<Callback>() {
            return callback.call(arguments);
        }
        if let Some(closure) = object.downcast_ref::<Closure>() {
            return closure.call(arguments).map_err(Exception::from);
        }
    }
    Err(Exception::other(
        "Error",
        format!("Value of type {} is not callable", value.debug_type()),
    ))
}
