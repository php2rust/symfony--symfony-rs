//! Port of `StopWorkerOnRestartSignalListener`: stops the worker when a
//! restart was requested (`messenger:stop-workers`) after it started.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/StopWorkerOnRestartSignalListener.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpString, Value, clock, ops};
use psr_cache::{CACHE_EXCEPTION, CacheItemInterface, CacheItemPoolInterface};
use psr_log::LoggerInterface;
use symfony_error_handler::Throwable as FlattenThrowable;

use super::subscriber;
use crate::event::{WorkerRunningEvent, WorkerStartedEvent};
use crate::exception::{Result, Throwable, ThrowableInterface, builtin_is_a};

/// What a pool threw, as a [`Throwable`]: a `Psr\Cache\CacheException`.
#[derive(Debug, Clone)]
pub struct CacheException(pub psr_cache::Throwable);

impl ThrowableInterface for CacheException {
    fn class(&self) -> String {
        CACHE_EXCEPTION.to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.to_string())
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class == CACHE_EXCEPTION || builtin_is_a("Exception", class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

impl FlattenThrowable for CacheException {
    fn class(&self) -> String {
        CACHE_EXCEPTION.to_owned()
    }

    fn message(&self) -> PhpString {
        PhpString::from(self.0.to_string())
    }
}

/// The cache pool a restart request is kept in (any PSR-6 pool): what
/// the listener and `messenger:stop-workers` do with its item.
pub trait RestartSignalPool: Send + Sync {
    /// `isHit()` and `get()` of `getItem($key)`: `None` on a miss.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn hit(&self, key: &str) -> Result<Option<Value>>;

    /// The values of the items that `getItems($keys)` hits.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn hits(&self, keys: &[String]) -> Result<Vec<Value>> {
        let mut hits = Vec::new();
        for key in keys {
            hits.extend(self.hit(key)?);
        }
        Ok(hits)
    }

    /// `$item = getItem($key); $item->set($value); save($item)`.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn set_and_save(&self, key: &str, value: Value) -> Result<bool>;
}

pub(crate) fn cache_exception(error: psr_cache::Throwable) -> Throwable {
    Arc::new(CacheException(error))
}

impl<P: CacheItemPoolInterface + ?Sized> RestartSignalPool for P {
    fn hit(&self, key: &str) -> Result<Option<Value>> {
        let item = self.get_item(key.as_bytes()).map_err(cache_exception)?;
        if !item.is_hit() {
            return Ok(None);
        }
        Ok(Some(item.get()))
    }

    fn hits(&self, keys: &[String]) -> Result<Vec<Value>> {
        let keys: Vec<&[u8]> = keys.iter().map(String::as_bytes).collect();
        let items = self.get_items(&keys).map_err(cache_exception)?;
        Ok(items
            .iter()
            .filter(|item| item.is_hit())
            .map(CacheItemInterface::get)
            .collect())
    }

    fn set_and_save(&self, key: &str, value: Value) -> Result<bool> {
        let mut item = self.get_item(key.as_bytes()).map_err(cache_exception)?;
        item.set(value);
        Ok(self.save(&item))
    }
}

/// `StopWorkerOnRestartSignalListener`.
pub struct StopWorkerOnRestartSignalListener {
    cache_pool: Arc<dyn RestartSignalPool>,
    logger: Option<Arc<dyn LoggerInterface>>,
    worker_started_at: Mutex<f64>,
}

impl fmt::Debug for StopWorkerOnRestartSignalListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StopWorkerOnRestartSignalListener")
            .finish_non_exhaustive()
    }
}

impl StopWorkerOnRestartSignalListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnRestartSignalListener";
    pub const RESTART_REQUESTED_TIMESTAMP_KEY: &'static str = "workers.restart_requested_timestamp";

    /// The key of the restart signal of one transport's workers.
    pub(crate) fn transport_key(transport_name: &str) -> String {
        format!(
            "{}.{}",
            Self::RESTART_REQUESTED_TIMESTAMP_KEY,
            String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(
                transport_name.as_bytes()
            ))
        )
    }

    /// `new StopWorkerOnRestartSignalListener($cachePool, $logger)`.
    pub fn new(
        cache_pool: Arc<dyn RestartSignalPool>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            cache_pool,
            logger,
            worker_started_at: Mutex::new(0.0),
        }
    }

    /// `onWorkerStarted()`.
    pub fn on_worker_started(&self, _event: &WorkerStartedEvent) {
        *self
            .worker_started_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = clock::microtime();
    }

    /// `onWorkerRunning($event)`.
    ///
    /// # Errors
    ///
    /// What the cache pool throws.
    pub fn on_worker_running(&self, event: &WorkerRunningEvent) -> Result<()> {
        if self.should_restart(event.get_worker().get_metadata().get_transport_names())? {
            event.get_worker().stop();
            if let Some(logger) = &self.logger {
                logger.info(
                    "Worker stopped because a restart was requested.",
                    Vec::new(),
                );
            }
        }
        Ok(())
    }

    fn should_restart(&self, transport_names: &[String]) -> Result<bool> {
        let mut keys = vec![Self::RESTART_REQUESTED_TIMESTAMP_KEY.to_owned()];
        keys.extend(transport_names.iter().map(|name| Self::transport_key(name)));

        let started_at = *self
            .worker_started_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Ok(self
            .cache_pool
            .hits(&keys)?
            .iter()
            .any(|requested_at| ops::less(&Value::Float(started_at), requested_at)))
    }
}

subscriber!(StopWorkerOnRestartSignalListener, StopWorkerOnRestartSignalListener::CLASS, [
    WorkerStartedEvent => "onWorkerStarted" => on_worker_started;
    WorkerRunningEvent => "onWorkerRunning" => on_worker_running;
]);
