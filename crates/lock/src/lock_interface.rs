//! `LockInterface` and `SharedLockInterface`.
//!
//! Upstream: symfony/lock LockInterface.php SharedLockInterface.php

use crate::exception::Result;

/// `LockInterface`.
pub trait LockInterface: Send + Sync {
    /// `acquire($blocking)`: whether the lock was acquired. In blocking
    /// mode a conflict is thrown (`LockConflictedException`); a store
    /// failure is a `LockAcquiringException`.
    fn acquire(&self, blocking: bool) -> Result<bool>;

    /// `refresh($ttl)`: extends the lock by `ttl` seconds (the lock's own
    /// TTL when `None`).
    fn refresh(&self, ttl: Option<f64>) -> Result<()>;

    /// `isAcquired()`.
    fn is_acquired(&self) -> Result<bool>;

    /// `release()`.
    fn release(&self) -> Result<()>;

    /// `isExpired()`.
    fn is_expired(&self) -> bool;

    /// `getRemainingLifetime()`: seconds, or `None` for a lock without
    /// expiry.
    fn get_remaining_lifetime(&self) -> Option<f64>;
}

/// `SharedLockInterface`.
pub trait SharedLockInterface: LockInterface {
    /// `acquireRead($blocking)`: acquires the lock for reading.
    fn acquire_read(&self, blocking: bool) -> Result<bool>;
}
