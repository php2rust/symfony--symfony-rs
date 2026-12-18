//! `SemaphoreFactory`: makes semaphores on one store.
//!
//! Upstream: symfony/semaphore SemaphoreFactory.php

use std::fmt;

use crate::exception::Result;
use crate::key::Key;
use crate::persisting_store_interface::Store;
use crate::semaphore::{Logger, Semaphore};

/// `createSemaphore()`'s and `createSemaphoreFromKey()`'s default TTL.
pub const DEFAULT_TTL: f64 = 300.0;

/// `SemaphoreFactory`.
#[derive(Clone)]
pub struct SemaphoreFactory {
    store: Store,
    logger: Option<Logger>,
}

impl SemaphoreFactory {
    /// `new SemaphoreFactory($store)`.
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

    /// The store the semaphores use.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// `createSemaphore($resource, $limit, $weight, $ttlInSecond,
    /// $autoRelease)`.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` of an invalid limit or weight.
    pub fn create_semaphore(
        &self,
        resource: &str,
        limit: i64,
        weight: i64,
        ttl_in_second: f64,
        auto_release: bool,
    ) -> Result<Semaphore> {
        Ok(self.create_semaphore_from_key(
            Key::new(resource, limit, weight)?,
            ttl_in_second,
            auto_release,
        ))
    }

    /// `createSemaphoreFromKey($key, $ttlInSecond, $autoRelease)`: a
    /// semaphore that shares the key's state.
    pub fn create_semaphore_from_key(
        &self,
        key: Key,
        ttl_in_second: f64,
        auto_release: bool,
    ) -> Semaphore {
        let mut semaphore =
            Semaphore::new(key, Store::clone(&self.store), ttl_in_second, auto_release);
        if let Some(logger) = &self.logger {
            semaphore.set_logger(Logger::clone(logger));
        }
        semaphore
    }
}

impl fmt::Debug for SemaphoreFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SemaphoreFactory")
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}
