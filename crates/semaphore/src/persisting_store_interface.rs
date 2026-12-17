//! `PersistingStoreInterface`.
//!
//! Upstream: symfony/semaphore PersistingStoreInterface.php

use std::fmt;
use std::sync::Arc;

use crate::exception::Result;
use crate::key::Key;

/// `PersistingStoreInterface`.
pub trait PersistingStoreInterface: Send + Sync + fmt::Debug {
    /// `save($key, $ttlInSecond)`: stores the resource if the semaphore
    /// has room for the key's weight (`SemaphoreAcquiringException`
    /// otherwise).
    fn save(&self, key: &Key, ttl_in_second: f64) -> Result<()>;

    /// `delete($key)`: removes the key from the semaphore.
    fn delete(&self, key: &Key) -> Result<()>;

    /// `exists($key)`: whether the key holds the semaphore.
    fn exists(&self, key: &Key) -> Result<bool>;

    /// `putOffExpiration($key, $ttlInSecond)`: extends the key's hold by
    /// `ttl` seconds (`SemaphoreExpiredException` once it is lost).
    fn put_off_expiration(&self, key: &Key, ttl_in_second: f64) -> Result<()>;

    /// `get_debug_type($store)`.
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Semaphore\\PersistingStoreInterface".to_owned()
    }
}

/// A shared store.
pub type Store = Arc<dyn PersistingStoreInterface>;
