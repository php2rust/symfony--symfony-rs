//! The locks of symfony/rate-limiter's limiters (feature `rate-limiter`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_rate_limiter::{LimiterLock, LimiterLockFactory, LockError};

use crate::exception::Exception;
use crate::lock::Lock;
use crate::lock_factory::{DEFAULT_TTL, LockFactory};
use crate::lock_interface::LockInterface;
use crate::no_lock::NoLock;

pub(crate) fn error(e: &Exception) -> LockError {
    LockError {
        class: e.class_name().to_owned(),
        message: e.message().to_owned(),
        parents: e.class().parents().into_iter().map(str::to_owned).collect(),
    }
}

fn acquire(lock: &dyn LockInterface) -> Result<(), LockError> {
    // A blocking acquire() that fails throws.
    lock.acquire(true).map(|_| ()).map_err(|e| error(&e))
}

impl LimiterLock for Lock {
    fn acquire(&self) -> Result<(), LockError> {
        acquire(self)
    }

    fn release(&self) -> Result<(), LockError> {
        LockInterface::release(self).map_err(|e| error(&e))
    }
}

impl LimiterLock for NoLock {
    fn acquire(&self) -> Result<(), LockError> {
        acquire(self)
    }

    fn release(&self) -> Result<(), LockError> {
        LockInterface::release(self).map_err(|e| error(&e))
    }
}

impl LimiterLockFactory for LockFactory {
    fn create_lock(&self, resource: &str) -> Arc<dyn LimiterLock> {
        Arc::new(Self::create_lock(self, resource, DEFAULT_TTL, true))
    }
}
