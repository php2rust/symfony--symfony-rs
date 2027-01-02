//! `CombinedStore`: a lock in several stores, held when a strategy's
//! quorum of them holds it.
//!
//! Upstream: symfony/lock Store/CombinedStore.php

use std::fmt;
use std::sync::Arc;

use psr_log::{ContextValue, LogLevel};

use crate::exception::{Exception, Result};
use crate::key::Key;
use crate::lock::{Logger, Store, exception_context};
use crate::persisting_store_interface::{PersistingStoreInterface, SharedLockStoreInterface};
use crate::php;
use crate::store::expiring_store_trait::check_not_expired;
use crate::strategy::StrategyInterface;

/// `CombinedStore::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\CombinedStore";

/// A shared strategy.
pub type Strategy = Arc<dyn StrategyInterface>;

/// `CombinedStore`.
pub struct CombinedStore {
    stores: Vec<Store>,
    strategy: Strategy,
    logger: Option<Logger>,
}

impl CombinedStore {
    /// `new CombinedStore($stores, $strategy)`. Upstream refuses an item
    /// that is not a `PersistingStoreInterface`; the type does here.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty list of stores.
    pub fn new(stores: Vec<Store>, strategy: Strategy) -> Result<Self> {
        if stores.is_empty() {
            return Err(Exception::invalid_argument(
                "At least one store must be specified.",
            ));
        }
        Ok(Self {
            stores,
            strategy,
            logger: None,
        })
    }

    /// `setLogger($logger)`.
    pub fn set_logger(&mut self, logger: Logger) {
        self.logger = Some(logger);
    }

    fn log(&self, level: LogLevel, message: &str, key: &Key, extra: Vec<(&str, ContextValue)>) {
        if let Some(logger) = &self.logger {
            let mut context = vec![("resource".to_owned(), ContextValue::Value(key.to_value()))];
            context.extend(
                extra
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value)),
            );
            logger.log(level, message, context);
        }
    }

    fn count(&self) -> i64 {
        i64::try_from(self.stores.len()).unwrap_or(i64::MAX)
    }

    /// `save()` and `saveRead()`: `save_one` on each store until the
    /// quorum cannot be met any more, then the quorum check.
    fn save_all(&self, key: &Key, save_one: impl Fn(&Store) -> Result<()>) -> Result<()> {
        let mut success_count = 0;
        let mut failure_count = 0;
        let mut failure: Option<Exception> = None;
        let stores_count = self.count();
        for store in &self.stores {
            match save_one(store) {
                Ok(()) => success_count += 1,
                Err(e) if e.is_exception() => {
                    self.log(
                        LogLevel::Debug,
                        "One store failed to save the \"{resource}\" lock.",
                        key,
                        vec![
                            ("store", ContextValue::String(store.debug_type())),
                            ("exception", exception_context(&e)),
                        ],
                    );
                    if failure.is_none() || e.is_conflicted() {
                        failure = Some(e);
                    }
                    failure_count += 1;
                }
                Err(e) => return Err(e),
            }
            if !self.strategy.can_be_met(failure_count, stores_count) {
                break;
            }
        }
        check_not_expired(self, key)?;
        if self.strategy.is_met(success_count, stores_count) {
            return Ok(());
        }
        self.log(
            LogLevel::Info,
            "Failed to store the \"{resource}\" lock. Quorum has not been met.",
            key,
            counts(success_count, failure_count),
        );
        // Clean up potential locks.
        self.delete(key)?;
        Err(failure.unwrap_or_else(Exception::conflicted))
    }
}

fn counts(success: i64, failure: i64) -> Vec<(&'static str, ContextValue)> {
    vec![
        ("success", ContextValue::Value(success.into())),
        ("failure", ContextValue::Value(failure.into())),
    ]
}

impl PersistingStoreInterface for CombinedStore {
    fn save(&self, key: &Key) -> Result<()> {
        self.save_all(key, |store| store.save(key))
    }

    fn delete(&self, key: &Key) -> Result<()> {
        for store in &self.stores {
            match store.delete(key) {
                Ok(()) => {}
                Err(e) if e.is_exception() => self.log(
                    LogLevel::Notice,
                    "One store failed to delete the \"{resource}\" lock.",
                    key,
                    vec![
                        ("store", ContextValue::String(store.debug_type())),
                        ("exception", exception_context(&e)),
                    ],
                ),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        let mut success_count = 0;
        let mut failure_count = 0;
        let stores_count = self.count();
        for store in &self.stores {
            match store.exists(key) {
                Ok(true) => success_count += 1,
                Ok(false) => failure_count += 1,
                Err(e) if e.is_exception() => {
                    self.log(
                        LogLevel::Debug,
                        "One store failed to check the \"{resource}\" lock.",
                        key,
                        vec![
                            ("store", ContextValue::String(store.debug_type())),
                            ("exception", exception_context(&e)),
                        ],
                    );
                    failure_count += 1;
                }
                Err(e) => return Err(e),
            }
            if self.strategy.is_met(success_count, stores_count) {
                return Ok(true);
            }
            if !self.strategy.can_be_met(failure_count, stores_count) {
                return Ok(false);
            }
        }
        Ok(false)
    }

    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()> {
        let mut success_count = 0;
        let mut failure_count = 0;
        let stores_count = self.count();
        let expire_at = php::microtime() + ttl;
        for store in &self.stores {
            let mut adjusted_ttl = expire_at - php::microtime();
            if adjusted_ttl <= 0.0 {
                self.log(
                    LogLevel::Debug,
                    "Stores took to long to put off the expiration of the \"{resource}\" lock.",
                    key,
                    vec![
                        ("store", ContextValue::String(store.debug_type())),
                        ("ttl", ContextValue::Value(ttl.into())),
                    ],
                );
                key.reduce_lifetime(0.0);
                break;
            }
            // Some stores reject TTLs below 1 second: don't let the time spent so far push a valid TTL under that limit
            if ttl >= 1.0 && adjusted_ttl < 1.0 {
                adjusted_ttl = 1.0;
            }
            match store.put_off_expiration(key, adjusted_ttl) {
                Ok(()) => success_count += 1,
                Err(e) if e.is_exception() => {
                    self.log(
                        LogLevel::Debug,
                        "One store failed to put off the expiration of the \"{resource}\" lock.",
                        key,
                        vec![
                            ("store", ContextValue::String(store.debug_type())),
                            ("exception", exception_context(&e)),
                        ],
                    );
                    failure_count += 1;
                }
                Err(e) => return Err(e),
            }
            if !self.strategy.can_be_met(failure_count, stores_count) {
                break;
            }
        }
        check_not_expired(self, key)?;
        if self.strategy.is_met(success_count, stores_count) {
            return Ok(());
        }
        self.log(
            LogLevel::Notice,
            "Failed to define the expiration for the \"{resource}\" lock. Quorum has not been met.",
            key,
            counts(success_count, failure_count),
        );
        // Clean up potential locks.
        self.delete(key)?;
        Err(Exception::conflicted())
    }

    fn as_shared(&self) -> Option<&dyn SharedLockStoreInterface> {
        Some(self)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}

impl SharedLockStoreInterface for CombinedStore {
    fn save_read(&self, key: &Key) -> Result<()> {
        self.save_all(key, |store| match store.as_shared() {
            Some(shared) => shared.save_read(key),
            None => store.save(key),
        })
    }
}

impl fmt::Debug for CombinedStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CombinedStore")
            .field("stores", &self.stores)
            .field("strategy", &self.strategy)
            .finish_non_exhaustive()
    }
}
