//! `SemaphoreInterface`.
//!
//! Upstream: symfony/semaphore SemaphoreInterface.php

use crate::exception::Result;

/// `SemaphoreInterface`.
pub trait SemaphoreInterface: Send + Sync {
    /// `acquire()`: whether the semaphore was acquired; a store failure is
    /// a `RuntimeException`.
    fn acquire(&self) -> Result<bool>;

    /// `refresh($ttlInSecond)`: extends the hold by `ttl` seconds (the
    /// semaphore's own TTL when `None`).
    fn refresh(&self, ttl_in_second: Option<f64>) -> Result<()>;

    /// `isAcquired()`.
    fn is_acquired(&self) -> Result<bool>;

    /// `release()`.
    fn release(&self) -> Result<()>;

    /// `isExpired()`.
    fn is_expired(&self) -> bool;

    /// `getRemainingLifetime()`: seconds, or `None` for a semaphore
    /// without expiry.
    fn get_remaining_lifetime(&self) -> Option<f64>;
}
