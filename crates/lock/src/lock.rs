//! `Lock`: a lock on a key in a store, released when the last handle to
//! it is dropped (PHP's `__destruct()`) unless `autoRelease` is off.
//!
//! Upstream: symfony/lock Lock.php

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use psr_log::{ContextValue, LoggerInterface};

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::lock_interface::{LockInterface, SharedLockInterface};
use crate::persisting_store_interface::{PersistingStoreInterface, SharedLockStoreInterface};
use crate::php;

/// `Lock::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Lock";

/// A shared store.
pub type Store = Arc<dyn PersistingStoreInterface>;

/// A shared logger (`LoggerAwareTrait`).
pub type Logger = Arc<dyn LoggerInterface>;

/// `Lock`.
pub struct Lock {
    key: Key,
    store: Store,
    ttl: Option<f64>,
    auto_release: bool,
    dirty: AtomicBool,
    logger: Option<Logger>,
}

impl Lock {
    /// `new Lock($key, $store, $ttl, $autoRelease)`: `ttl` in seconds
    /// (`None`: no expiry), `auto_release` to release the lock when it is
    /// dropped.
    pub fn new(key: Key, store: Store, ttl: Option<f64>, auto_release: bool) -> Self {
        Self {
            key,
            store,
            ttl,
            auto_release,
            dirty: AtomicBool::new(false),
            logger: None,
        }
    }

    /// `setLogger($logger)`.
    pub fn set_logger(&mut self, logger: Logger) {
        self.logger = Some(logger);
    }

    /// The lock's key.
    pub fn key(&self) -> &Key {
        &self.key
    }

    /// `__serialize()`: a lock cannot be serialized.
    pub fn serialize_data() -> Result<()> {
        Err(Exception::new(
            ExceptionClass::bad_method_call(),
            format!("Cannot serialize {CLASS}"),
        ))
    }

    fn set_dirty(&self, dirty: bool) {
        self.dirty.store(dirty, Ordering::SeqCst);
    }

    fn log(&self, level: psr_log::LogLevel, message: &str, extra: Vec<(&str, ContextValue)>) {
        if let Some(logger) = &self.logger {
            let mut context = vec![(
                "resource".to_owned(),
                ContextValue::Value(self.key.to_value()),
            )];
            context.extend(
                extra
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value)),
            );
            logger.log(level, message, context);
        }
    }

    /// The store's `save()` (or `saveRead()`), retried every 100 ms
    /// (± 10 ms) on a conflict when blocking on a store that cannot wait.
    fn save_with(
        &self,
        blocking: bool,
        save: impl Fn() -> Result<()>,
        wait: Option<&dyn Fn() -> Result<()>>,
    ) -> Result<()> {
        if !blocking {
            return save();
        }
        if let Some(wait) = wait {
            return wait();
        }
        loop {
            match save() {
                Ok(()) => return Ok(()),
                Err(e) if e.is_conflicted() => {
                    php::usleep((100 + php::random_int(-10, 10)) * 1000);
                    self.key.reset_lifetime();
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// The common part of `acquire()` and `acquireRead()` after the save.
    fn after_save(&self, success: &str) -> Result<bool> {
        self.set_dirty(true);
        self.log(psr_log::LogLevel::Debug, success, vec![]);
        if self.ttl.is_some_and(|ttl| ttl != 0.0) {
            self.refresh(None)?;
        }
        if self.key.is_expired() {
            // Errors are swallowed so as not to hide the original issue.
            let _ = self.release();
            return Err(Exception::new(
                ExceptionClass::LockExpired,
                format!("Failed to store the \"{}\" lock.", self.key),
            ));
        }
        Ok(true)
    }

    /// The `catch` blocks of `acquire()` and `acquireRead()`.
    fn acquire_failed(
        &self,
        e: Exception,
        blocking: bool,
        expires_at: Option<f64>,
    ) -> Result<bool> {
        if e.is_conflicted() {
            self.restore_expiring_time(expires_at);
            self.log(
                psr_log::LogLevel::Info,
                "Failed to acquire the \"{resource}\" lock. Someone else already acquired the lock.",
                vec![],
            );
            return if blocking { Err(e) } else { Ok(false) };
        }
        if !e.is_exception() {
            return Err(e);
        }
        self.reduce_expiring_time(expires_at);
        self.log(
            psr_log::LogLevel::Notice,
            "Failed to acquire the \"{resource}\" lock.",
            vec![("exception", exception_context(&e))],
        );
        Err(Exception::with(
            ExceptionClass::LockAcquiring,
            format!("Failed to acquire the \"{}\" lock.", self.key),
            0,
            Some(e),
        ))
    }

    fn try_acquire(&self, blocking: bool) -> Result<bool> {
        let store = &self.store;
        let wait = store
            .as_blocking()
            .map(|blocking_store| move || blocking_store.wait_and_save(&self.key));
        self.save_with(
            blocking,
            || store.save(&self.key),
            wait.as_ref().map(|wait| wait as &dyn Fn() -> Result<()>),
        )?;
        self.after_save("Successfully acquired the \"{resource}\" lock.")
    }

    fn try_acquire_read(
        &self,
        shared: &dyn SharedLockStoreInterface,
        blocking: bool,
    ) -> Result<bool> {
        let wait = self
            .store
            .as_blocking_shared()
            .map(|blocking_store| move || blocking_store.wait_and_save_read(&self.key));
        self.save_with(
            blocking,
            || shared.save_read(&self.key),
            wait.as_ref().map(|wait| wait as &dyn Fn() -> Result<()>),
        )?;
        self.after_save("Successfully acquired the \"{resource}\" lock for reading.")
    }

    fn try_refresh(&self, ttl: f64) -> Result<()> {
        self.key.reset_lifetime();
        self.store.put_off_expiration(&self.key, ttl)?;
        self.set_dirty(true);
        if self.key.is_expired() {
            // Errors are swallowed so as not to hide the original issue.
            let _ = self.release();
            return Err(Exception::new(
                ExceptionClass::LockExpired,
                format!(
                    "Failed to put off the expiration of the \"{}\" lock within the specified time.",
                    self.key
                ),
            ));
        }
        self.log(
            psr_log::LogLevel::Debug,
            "Expiration defined for \"{resource}\" lock for \"{ttl}\" seconds.",
            vec![("ttl", ContextValue::Value(ttl.into()))],
        );
        Ok(())
    }

    /// `getExpiringTime()`.
    fn get_expiring_time(&self) -> Option<f64> {
        self.key
            .get_remaining_lifetime()
            .map(|lifetime| php::microtime() + lifetime)
    }

    /// `restoreExpiringTime($expiresAt)`: stores set the lifetime of the key
    /// before they know whether it gets the lock. After a failure, the key
    /// still has the lock that it had before, if any, and that one expires
    /// when it did before.
    fn restore_expiring_time(&self, expires_at: Option<f64>) {
        if expires_at.is_some() {
            self.key.reset_lifetime();
            self.reduce_expiring_time(expires_at);
        }
    }

    /// The key expires at `expires_at` at the latest.
    fn reduce_expiring_time(&self, expires_at: Option<f64>) {
        if let Some(expires_at) = expires_at {
            self.key.reduce_lifetime(expires_at - php::microtime());
        }
    }

    fn try_release(&self) -> Result<()> {
        let deleted = self.store.delete(&self.key).and_then(|()| {
            self.set_dirty(false);
            if self.store.exists(&self.key)? {
                return Err(Exception::new(
                    ExceptionClass::LockReleasing,
                    format!(
                        "Failed to release the \"{}\" lock, the resource is still locked.",
                        self.key
                    ),
                ));
            }
            Ok(())
        });
        match deleted {
            Err(e) if !e.is_releasing() && e.is_exception() => Err(Exception::with(
                ExceptionClass::LockReleasing,
                format!("Failed to release the \"{}\" lock.", self.key),
                0,
                Some(e),
            )),
            other => other,
        }
    }
}

/// An exception as a log context value.
pub(crate) fn exception_context(e: &Exception) -> ContextValue {
    ContextValue::Exception(Arc::new(e.clone()))
}

impl LockInterface for Lock {
    fn acquire(&self, blocking: bool) -> Result<bool> {
        let expires_at = self.get_expiring_time();
        self.key.reset_lifetime();
        self.try_acquire(blocking)
            .or_else(|e| self.acquire_failed(e, blocking, expires_at))
    }

    fn refresh(&self, ttl: Option<f64>) -> Result<()> {
        let ttl = ttl.or(self.ttl).filter(|ttl| *ttl != 0.0).ok_or_else(|| {
            Exception::invalid_argument("You have to define an expiration duration.")
        })?;
        let expires_at = self.get_expiring_time();
        self.try_refresh(ttl).map_err(|e| {
            if e.is_conflicted() {
                self.set_dirty(false);
                self.log(
                    psr_log::LogLevel::Notice,
                    "Failed to define an expiration for the \"{resource}\" lock, someone else acquired the lock.",
                    vec![],
                );
                return e;
            }
            if !e.is_exception() {
                return e;
            }
            self.reduce_expiring_time(expires_at);
            self.log(
                psr_log::LogLevel::Notice,
                "Failed to define an expiration for the \"{resource}\" lock.",
                vec![("exception", exception_context(&e))],
            );
            Exception::with(
                ExceptionClass::LockAcquiring,
                format!("Failed to define an expiration for the \"{}\" lock.", self.key),
                0,
                Some(e),
            )
        })
    }

    fn is_acquired(&self) -> Result<bool> {
        let acquired = self.store.exists(&self.key)?;
        self.set_dirty(acquired);
        Ok(acquired)
    }

    fn release(&self) -> Result<()> {
        match self.try_release() {
            Ok(()) => {
                self.log(
                    psr_log::LogLevel::Debug,
                    "Successfully released the \"{resource}\" lock.",
                    vec![],
                );
                Ok(())
            }
            Err(e) => {
                if e.is_releasing() {
                    self.log(
                        psr_log::LogLevel::Notice,
                        "Failed to release the \"{resource}\" lock.",
                        vec![],
                    );
                }
                Err(e)
            }
        }
    }

    fn is_expired(&self) -> bool {
        self.key.is_expired()
    }

    fn get_remaining_lifetime(&self) -> Option<f64> {
        self.key.get_remaining_lifetime()
    }
}

impl SharedLockInterface for Lock {
    fn acquire_read(&self, blocking: bool) -> Result<bool> {
        let Some(shared) = self.store.as_shared() else {
            self.log(
                psr_log::LogLevel::Debug,
                "Store does not support ReadLocks, fallback to WriteLock.",
                vec![],
            );

            return self.acquire(blocking);
        };

        let expires_at = self.get_expiring_time();
        self.key.reset_lifetime();
        self.try_acquire_read(shared, blocking)
            .or_else(|e| self.acquire_failed(e, blocking, expires_at))
    }
}

/// `__destruct()`: releases a lock this instance acquired, unless
/// `autoRelease` is off. Errors are dropped, as there is no caller.
impl Drop for Lock {
    fn drop(&mut self) {
        if !self.auto_release || !self.dirty.load(Ordering::SeqCst) {
            return;
        }
        if matches!(self.is_acquired(), Ok(true)) {
            let _ = self.release();
        }
    }
}

impl fmt::Debug for Lock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lock")
            .field("key", &self.key)
            .field("store", &self.store)
            .field("ttl", &self.ttl)
            .field("auto_release", &self.auto_release)
            .field("dirty", &self.dirty)
            .finish_non_exhaustive()
    }
}
