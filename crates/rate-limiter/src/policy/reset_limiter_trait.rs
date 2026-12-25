//! Port of Symfony\Component\RateLimiter\Policy\ResetLimiterTrait.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Policy/ResetLimiterTrait.php

use crate::exception::Error;
use crate::lock::LimiterLock;
use crate::storage::storage_interface::StorageInterface;

/// `reset()`: deletes the limiter's state. The lock is released even when
/// it could not be acquired, as in PHP's `finally`.
pub(crate) fn reset(
    lock: Option<&dyn LimiterLock>,
    storage: &dyn StorageInterface,
    id: &str,
) -> Result<(), Error> {
    let Some(lock) = lock else {
        return storage.delete(id);
    };
    let result = lock
        .acquire()
        .map_err(Error::Lock)
        .and_then(|()| storage.delete(id));
    lock.release()?;
    result
}

/// What each `reserve()` does around its body: `$this->lock?->acquire(true);
/// try { ... } finally { $this->lock?->release(); }`. An exception of
/// `release()` replaces the one of the body.
pub(crate) fn locked<T>(
    lock: Option<&dyn LimiterLock>,
    body: impl FnOnce() -> Result<T, Error>,
) -> Result<T, Error> {
    let Some(lock) = lock else {
        return body();
    };
    lock.acquire()?;
    let result = body();
    lock.release()?;
    result
}
