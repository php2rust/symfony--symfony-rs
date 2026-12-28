//! `get()` on a pool that is a container value, with a PHP callable: the
//! callback of a Rust pool is a closure, which has no service id, so the
//! callable and the pool of the call that runs are kept beside it for the
//! [`EarlyExpirationDispatcher`](super::EarlyExpirationDispatcher).
//!
//! Upstream: none

use std::cell::RefCell;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_cache::Throwable;

use super::CallbackObject;
use crate::cache_item::CacheItem;
use crate::exception::Exception;

/// `$callback` and `$pool`.
type Call = (Value, Value);

thread_local! {
    static CALL: RefCell<Option<Call>> = const { RefCell::new(None) };
}

/// The callable and the pool of the [`get`] that runs, once: a `get()`
/// inside a computation has its own.
pub(super) fn take() -> Option<Call> {
    CALL.with_borrow_mut(Option::take)
}

/// Puts the call that ran before back.
struct Restore(Option<Call>);

impl Drop for Restore {
    fn drop(&mut self) {
        CALL.set(self.0.take());
    }
}

/// `$pool->get($key, $callback, $beta)`: `pool` is a cache pool service,
/// `callback` an invokable [`CallbackObject`] (or `[$it, '__invoke']`). A
/// pool with an early expiration message bus names both by their service
/// ids in its message.
///
/// # Errors
///
/// A `LogicException` for a value that is not a pool with `get()` or not a
/// callback made here; what the pool and the computation throw.
pub fn get(
    pool: &Value,
    key: &[u8],
    callback: &Value,
    beta: Option<f64>,
) -> Result<Value, Throwable> {
    let adapter = crate::dependency_injection::pool_of(pool)
        .ok_or_else(|| Exception::logic("The pool is not a cache pool made here."))?;
    let cache = adapter.as_cache().ok_or_else(|| {
        Exception::logic(format!(
            "The pool \"{}\" is not a CacheInterface.",
            adapter.debug_type()
        ))
    })?;
    let computation = CallbackObject::of(callback)
        .ok_or_else(|| Exception::logic("The callback is not a computation service made here."))?;
    let _restore = Restore(CALL.replace(Some((callback.clone(), pool.clone()))));
    cache.get(
        key,
        &mut |item: &mut CacheItem, save: &mut bool| {
            // No wrapper took the call: it is not that of a get() inside
            // the computation.
            take();
            computation.invoke(item, save)
        },
        beta,
        &mut PhpArray::new(),
    )
}
