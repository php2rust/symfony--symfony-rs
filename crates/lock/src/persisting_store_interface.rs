//! The store interfaces: `PersistingStoreInterface` and the optional
//! abilities a store adds (`BlockingStoreInterface`,
//! `SharedLockStoreInterface`, `BlockingSharedLockStoreInterface`).
//!
//! PHP's `$store instanceof BlockingStoreInterface` is
//! [`PersistingStoreInterface::as_blocking`] here, and so on for the other
//! interfaces.
//!
//! Upstream: symfony/lock PersistingStoreInterface.php BlockingStoreInterface.php SharedLockStoreInterface.php BlockingSharedLockStoreInterface.php

use std::any::Any;
use std::fmt;

use crate::exception::Result;
use crate::key::Key;

/// `PersistingStoreInterface`.
pub trait PersistingStoreInterface: Send + Sync + fmt::Debug {
    /// `save($key)`: stores the resource if no one else locked it
    /// (`LockConflictedException` otherwise, `LockAcquiringException` on a
    /// failure).
    fn save(&self, key: &Key) -> Result<()>;

    /// `delete($key)`: removes the resource if `key` owns it; does nothing
    /// when another key owns it.
    fn delete(&self, key: &Key) -> Result<()>;

    /// `exists($key)`: whether `key` owns the lock on the resource.
    fn exists(&self, key: &Key) -> Result<bool>;

    /// `putOffExpiration($key, $ttl)`: extends the lock by `ttl` seconds.
    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()>;

    /// `$store instanceof BlockingStoreInterface`.
    fn as_blocking(&self) -> Option<&dyn BlockingStoreInterface> {
        None
    }

    /// `$store instanceof SharedLockStoreInterface`.
    fn as_shared(&self) -> Option<&dyn SharedLockStoreInterface> {
        None
    }

    /// `$store instanceof BlockingSharedLockStoreInterface`.
    fn as_blocking_shared(&self) -> Option<&dyn BlockingSharedLockStoreInterface> {
        None
    }

    /// The store, when its class has a `close()` method.
    fn as_closeable(&self) -> Option<&dyn CloseableStore> {
        None
    }

    /// `get_debug_type($store)`, for log contexts.
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Lock\\PersistingStoreInterface".to_owned()
    }

    /// The store as `Any`, for `$store instanceof <a store class>` (a
    /// store that gives `None` is of no other class).
    fn as_any(&self) -> Option<&dyn Any> {
        None
    }
}

/// A store that has a `close()` method (upstream has no interface for
/// it: the kernel calls the method at shutdown when it exists).
pub trait CloseableStore {
    /// `close()`: closes the connection that the store created itself.
    ///
    /// # Errors
    ///
    /// The store's exception.
    fn close(&self) -> Result<()>;
}

/// `BlockingStoreInterface`.
pub trait BlockingStoreInterface: PersistingStoreInterface {
    /// `waitAndSave($key)`: waits until the resource is free, then stores
    /// it.
    fn wait_and_save(&self, key: &Key) -> Result<()>;
}

/// `SharedLockStoreInterface`.
pub trait SharedLockStoreInterface: PersistingStoreInterface {
    /// `saveRead($key)`: stores the resource for reading if no one locked
    /// it for writing.
    fn save_read(&self, key: &Key) -> Result<()>;
}

/// `BlockingSharedLockStoreInterface`.
pub trait BlockingSharedLockStoreInterface: SharedLockStoreInterface {
    /// `waitAndSaveRead($key)`: waits until the resource is free for
    /// reading, then stores it.
    fn wait_and_save_read(&self, key: &Key) -> Result<()>;
}
