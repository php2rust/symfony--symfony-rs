//! `LockFactory`: makes locks on one store.
//!
//! Upstream: symfony/lock LockFactory.php

use std::fmt;

use crate::key::Key;
use crate::lock::{Lock, Logger, Store};

/// `LockFactory`.
#[derive(Clone)]
pub struct LockFactory {
    store: Store,
    logger: Option<Logger>,
}

impl LockFactory {
    /// `new LockFactory($store)`.
    pub fn new(store: Store) -> Self {
        Self {
            store,
            logger: None,
        }
    }

    /// `setLogger($logger)`.
    pub fn set_logger(&mut self, logger: Logger) {
        self.logger = Some(logger);
    }

    /// The store the locks use.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// `createLock($resource, $ttl = 300.0, $autoRelease = true)`.
    pub fn create_lock(&self, resource: &str, ttl: Option<f64>, auto_release: bool) -> Lock {
        self.create_lock_from_key(Key::new(resource), ttl, auto_release)
    }

    /// `createLockFromKey($key, $ttl = 300.0, $autoRelease = true)`: a
    /// lock that shares the key's state.
    pub fn create_lock_from_key(&self, key: Key, ttl: Option<f64>, auto_release: bool) -> Lock {
        let mut lock = Lock::new(key, Store::clone(&self.store), ttl, auto_release);
        if let Some(logger) = &self.logger {
            lock.set_logger(Logger::clone(logger));
        }
        lock
    }
}

/// `createLock()`'s and `createLockFromKey()`'s default TTL.
pub const DEFAULT_TTL: Option<f64> = Some(300.0);

impl fmt::Debug for LockFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LockFactory")
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}
