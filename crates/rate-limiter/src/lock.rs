//! What the limiters need of symfony/lock: a `LockInterface` to acquire and
//! release, and a `LockFactory` that makes one for an id.
//!
//! symfony-lock implements both traits for its types with its feature
//! `rate-limiter`. This crate cannot depend on symfony-lock: symfony-lock
//! uses symfony-cache, which uses symfony-http-foundation, which uses this
//! crate.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

/// An exception of a lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockError {
    /// `$e::class`.
    pub class: String,
    /// `$e->getMessage()`.
    pub message: String,
    /// The parent classes and interfaces, as `instanceof` sees them.
    pub parents: Vec<String>,
}

impl LockError {
    /// `$e instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.eq_ignore_ascii_case(class)
            || self
                .parents
                .iter()
                .any(|parent| parent.eq_ignore_ascii_case(class))
    }
}

impl fmt::Display for LockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LockError {}

/// The part of `LockInterface` that a limiter calls.
pub trait LimiterLock: Send + Sync {
    /// `acquire(true)`: waits until the lock is acquired.
    ///
    /// # Errors
    ///
    /// What the lock throws.
    fn acquire(&self) -> Result<(), LockError>;

    /// `release()`.
    ///
    /// # Errors
    ///
    /// What the lock throws.
    fn release(&self) -> Result<(), LockError>;
}

/// The part of `LockFactory` that `RateLimiterFactory` calls.
pub trait LimiterLockFactory: Send + Sync {
    /// `createLock($resource)`.
    fn create_lock(&self, resource: &str) -> Arc<dyn LimiterLock>;
}
