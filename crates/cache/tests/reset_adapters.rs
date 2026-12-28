//! The `ShutdownAwareAdapter` and `ResettableAdapter` fixtures: array pools
//! that record the calls of `reset()`. Only the first one implements
//! `ShutdownInterface`.
//!
//! Upstream: symfony/cache Tests/Fixtures/ShutdownAwareAdapter.php Tests/Fixtures/ResettableAdapter.php

use std::sync::{Arc, Mutex};

use php2rs_rustfony_cache::{AdapterInterface, ArrayAdapter, CacheItem, ResettableInterface as _};
use psr_cache::{CacheItemPoolInterface, Throwable};

/// `new ShutdownAwareAdapter()` or `new ResettableAdapter()`.
pub struct ResetPool {
    inner: ArrayAdapter,
    shutdown_aware: bool,
    resets: Mutex<Vec<Vec<bool>>>,
}

impl ResetPool {
    pub fn shutdown_aware() -> Arc<Self> {
        Arc::new(Self {
            inner: ArrayAdapter::new(),
            shutdown_aware: true,
            resets: Mutex::default(),
        })
    }

    pub fn resettable() -> Arc<Self> {
        Arc::new(Self {
            inner: ArrayAdapter::new(),
            shutdown_aware: false,
            resets: Mutex::default(),
        })
    }

    /// `$this->resets`: the arguments of each `reset()`; the default of
    /// `ShutdownAwareAdapter::reset(bool $shutdown = false)` is one.
    pub fn resets(&self) -> Vec<Vec<bool>> {
        self.resets.lock().unwrap().clone()
    }

    fn record(&self, arguments: Vec<bool>) {
        self.resets.lock().unwrap().push(arguments);
        self.inner.reset();
    }
}

impl CacheItemPoolInterface for ResetPool {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        self.inner.get_item(key)
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        self.inner.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.inner.has_item(key)
    }

    fn clear(&self) -> bool {
        self.inner.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.inner.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.inner.delete_items(keys)
    }

    fn save(&self, item: &CacheItem) -> bool {
        self.inner.save(item)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.inner.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.inner.commit()
    }
}

impl AdapterInterface for ResetPool {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        self.inner.clear_prefix(prefix)
    }

    fn debug_type(&self) -> String {
        let class = if self.shutdown_aware {
            "ShutdownAwareAdapter"
        } else {
            "ResettableAdapter"
        };
        format!("Symfony\\Component\\Cache\\Tests\\Fixtures\\{class}")
    }

    fn reset_pool(&self) {
        self.record(if self.shutdown_aware {
            vec![false]
        } else {
            Vec::new()
        });
    }

    fn reset_pool_with(&self, shutdown: bool) {
        self.record(vec![shutdown]);
    }

    fn is_shutdown_aware_pool(&self) -> bool {
        self.shutdown_aware
    }
}

/// The two parts of `testResetForwardsTheShutdownFlagToShutdownAwarePoolsOnly`
/// for a pool that wraps one other pool: `wrap` is its constructor, and gives
/// the pool's `reset($shutdown)`.
pub fn reset_forwards_the_shutdown_flag<R: Fn(bool)>(
    wrap: impl Fn(Arc<dyn AdapterInterface>) -> R,
) {
    let inner = ResetPool::shutdown_aware();
    let reset = wrap(inner.clone());
    reset(false);
    reset(true);
    assert_eq!(vec![vec![false], vec![true]], inner.resets());

    let inner = ResetPool::resettable();
    wrap(inner.clone())(true);
    assert_eq!(vec![Vec::<bool>::new()], inner.resets());
}
