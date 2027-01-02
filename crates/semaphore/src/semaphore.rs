//! `Semaphore`: a key held in a store, released when it is dropped (PHP's
//! `__destruct()`) unless `autoRelease` is off.
//!
//! Upstream: symfony/semaphore Semaphore.php

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use psr_log::{ContextValue, LogLevel, LoggerInterface};

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::persisting_store_interface::Store;
use crate::php;
use crate::semaphore_interface::SemaphoreInterface;

/// `Semaphore::class`.
pub const CLASS: &str = "Symfony\\Component\\Semaphore\\Semaphore";

/// A shared logger (`LoggerAwareTrait`).
pub type Logger = Arc<dyn LoggerInterface>;

/// `Semaphore`.
pub struct Semaphore {
    key: Key,
    store: Store,
    ttl_in_second: f64,
    auto_release: bool,
    dirty: AtomicBool,
    logger: Option<Logger>,
}

impl Semaphore {
    /// `new Semaphore($key, $store, $ttlInSecond, $autoRelease)`.
    pub fn new(key: Key, store: Store, ttl_in_second: f64, auto_release: bool) -> Self {
        Self {
            key,
            store,
            ttl_in_second,
            auto_release,
            dirty: AtomicBool::new(false),
            logger: None,
        }
    }

    /// `new Semaphore($key, $store)`: 300 seconds, released when dropped.
    pub fn with_defaults(key: Key, store: Store) -> Self {
        Self::new(key, store, 300.0, true)
    }

    /// `setLogger($logger)`.
    pub fn set_logger(&mut self, logger: Logger) {
        self.logger = Some(logger);
    }

    /// The semaphore's key.
    pub fn key(&self) -> &Key {
        &self.key
    }

    /// `__serialize()`: a semaphore cannot be serialized.
    ///
    /// # Errors
    ///
    /// Always a `BadMethodCallException`.
    pub fn serialize_data() -> Result<()> {
        Err(Exception::new(
            ExceptionClass::bad_method_call(),
            format!("Cannot serialize {CLASS}"),
        ))
    }

    fn set_dirty(&self, dirty: bool) {
        self.dirty.store(dirty, Ordering::SeqCst);
    }

    fn log(&self, level: LogLevel, message: &str, extra: Vec<(&str, ContextValue)>) {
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
}

fn exception_context(e: &Exception) -> ContextValue {
    ContextValue::Exception(Arc::new(e.clone()))
}

impl SemaphoreInterface for Semaphore {
    fn acquire(&self) -> Result<bool> {
        self.key.reset_lifetime();
        self.key.reduce_lifetime(self.ttl_in_second);
        match self.store.save(&self.key, self.ttl_in_second) {
            Ok(()) => {
                self.set_dirty(true);
                self.log(
                    LogLevel::Debug,
                    "Successfully acquired the \"{resource}\" semaphore.",
                    vec![],
                );
                Ok(true)
            }
            Err(e) if e.class() == &ExceptionClass::SemaphoreAcquiring => {
                self.key.reset_lifetime();
                self.log(
                    LogLevel::Notice,
                    "Failed to acquire the \"{resource}\" semaphore. Someone else already acquired the semaphore.",
                    vec![],
                );
                Ok(false)
            }
            Err(e) if e.is_exception() => {
                self.key.reset_lifetime();
                self.log(
                    LogLevel::Notice,
                    "Failed to acquire the \"{resource}\" semaphore.",
                    vec![("exception", exception_context(&e))],
                );
                Err(Exception::with(
                    ExceptionClass::Runtime,
                    format!("Failed to acquire the \"{}\" semaphore.", self.key),
                    0,
                    Some(e),
                ))
            }
            Err(e) => Err(e),
        }
    }

    fn refresh(&self, ttl_in_second: Option<f64>) -> Result<()> {
        let ttl = ttl_in_second.unwrap_or(self.ttl_in_second);
        if ttl == 0.0 {
            return Err(Exception::invalid_argument(
                "You have to define an expiration duration.",
            ));
        }
        let expires_at = self
            .key
            .get_remaining_lifetime()
            .map(|remaining| php::microtime() + remaining);
        self.key.reset_lifetime();
        self.key.reduce_lifetime(ttl);
        match self.store.put_off_expiration(&self.key, ttl) {
            Ok(()) => {
                self.set_dirty(true);
                self.log(
                    LogLevel::Debug,
                    "Expiration defined for \"{resource}\" semaphore for \"{ttlInSecond}\" seconds.",
                    vec![(
                        "ttlInSecond",
                        ContextValue::Value(php2rs_compatibility_tools::value::Value::Float(ttl)),
                    )],
                );
                Ok(())
            }
            Err(e) if e.class() == &ExceptionClass::SemaphoreExpired => {
                self.key.reduce_lifetime(0.0);
                self.set_dirty(false);
                self.log(
                    LogLevel::Notice,
                    "Failed to define an expiration for the \"{resource}\" semaphore, the semaphore has expired.",
                    vec![],
                );
                Err(e)
            }
            Err(e) if e.is_exception() => {
                self.key.reset_lifetime();
                if let Some(expires_at) = expires_at {
                    self.key.reduce_lifetime(expires_at - php::microtime());
                }
                self.log(
                    LogLevel::Notice,
                    "Failed to define an expiration for the \"{resource}\" semaphore.",
                    vec![("exception", exception_context(&e))],
                );
                Err(Exception::with(
                    ExceptionClass::Runtime,
                    format!(
                        "Failed to define an expiration for the \"{}\" semaphore.",
                        self.key
                    ),
                    0,
                    Some(e),
                ))
            }
            Err(e) => Err(e),
        }
    }

    fn is_acquired(&self) -> Result<bool> {
        let acquired = self.store.exists(&self.key)?;
        self.set_dirty(acquired);
        Ok(acquired)
    }

    fn release(&self) -> Result<()> {
        match self.store.delete(&self.key) {
            Ok(()) => {
                self.set_dirty(false);
                Ok(())
            }
            Err(e) if e.class() == &ExceptionClass::SemaphoreReleasing => Err(e),
            Err(e) if e.is_exception() => {
                self.log(
                    LogLevel::Notice,
                    "Failed to release the \"{resource}\" semaphore.",
                    vec![],
                );
                Err(Exception::with(
                    ExceptionClass::Runtime,
                    format!("Failed to release the \"{}\" semaphore.", self.key),
                    0,
                    Some(e),
                ))
            }
            Err(e) => Err(e),
        }
    }

    fn is_expired(&self) -> bool {
        self.key.is_expired()
    }

    fn get_remaining_lifetime(&self) -> Option<f64> {
        self.key.get_remaining_lifetime()
    }
}

/// `__destruct()`: releases a semaphore this instance acquired, unless
/// `autoRelease` is off. Errors are dropped, as there is no caller.
impl Drop for Semaphore {
    fn drop(&mut self) {
        if !self.auto_release || !self.dirty.load(Ordering::SeqCst) {
            return;
        }
        if matches!(self.is_acquired(), Ok(true)) {
            let _ = self.release();
        }
    }
}

impl fmt::Debug for Semaphore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Semaphore")
            .field("key", &self.key)
            .field("store", &self.store)
            .field("ttl_in_second", &self.ttl_in_second)
            .field("auto_release", &self.auto_release)
            .field("dirty", &self.dirty)
            .finish_non_exhaustive()
    }
}
