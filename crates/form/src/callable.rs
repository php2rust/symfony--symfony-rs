//! A PHP `callable` that the form component stores and calls: a closure,
//! or a method that the program gives as one.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::Value;

use crate::exception::Error;

/// The function behind a [`Callable`].
type CallableFn = dyn Fn(&[Value]) -> Result<Value, Error> + Send + Sync;

/// A PHP `callable`: called with PHP's arguments, it returns a value or
/// throws. Clones are the same callable (`===` is [`Callable::ptr_eq`]).
#[derive(Clone)]
pub struct Callable(Arc<CallableFn>);

impl Callable {
    /// A callable that runs `f`.
    pub fn new(f: impl Fn(&[Value]) -> Result<Value, Error> + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    /// `$callable(...$arguments)`.
    ///
    /// # Errors
    ///
    /// What the callable throws.
    pub fn call(&self, arguments: &[Value]) -> Result<Value, Error> {
        (self.0)(arguments)
    }

    /// Whether both are the same callable.
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Callable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Callable")
    }
}
