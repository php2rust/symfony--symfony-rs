//! A PHPUnit mock of a pool, for the `testPrune` tests of
//! TagAwareAdapterTest.php and ChainAdapterTest.php: the
//! `PrunableAdapter` fixture interface.
//!
//! Upstream: symfony/cache Tests/Fixtures/PrunableAdapter.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_cache::{AdapterInterface, CacheItem};
use psr_cache::{CacheItemPoolInterface, Throwable};

/// A PHPUnit mock of a pool: `createMock(PrunableAdapter::class)` with
/// `prune()` giving `prune`, or `createStub(AdapterInterface::class)`
/// (`prune` `None`: not a `PruneableInterface`). Counts the `prune()`
/// calls.
pub struct PoolStub {
    prune: Option<bool>,
    pub prune_calls: AtomicUsize,
}

impl PoolStub {
    pub fn new(prune: Option<bool>) -> Arc<Self> {
        Arc::new(Self {
            prune,
            prune_calls: AtomicUsize::new(0),
        })
    }
}

impl CacheItemPoolInterface for PoolStub {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        Ok(CacheItem::with_key(key))
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        Ok(keys.iter().map(|key| CacheItem::with_key(key)).collect())
    }

    fn has_item(&self, _: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn clear(&self) -> bool {
        false
    }

    fn delete_item(&self, _: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn delete_items(&self, _: &[&[u8]]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn save(&self, _: &CacheItem) -> bool {
        false
    }

    fn save_deferred(&self, _: &CacheItem) -> bool {
        false
    }

    fn commit(&self) -> bool {
        false
    }
}

impl AdapterInterface for PoolStub {
    fn clear_prefix(&self, _: &[u8]) -> bool {
        false
    }

    fn debug_type(&self) -> String {
        "MockObject_PrunableAdapter".to_owned()
    }

    fn prune_pool(&self) -> Option<bool> {
        let prune = self.prune?;
        self.prune_calls.fetch_add(1, Ordering::SeqCst);
        Some(prune)
    }
}
