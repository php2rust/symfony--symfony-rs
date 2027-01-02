//! The `ExternalAdapter` fixture: a PSR-6 pool that is not an
//! `AdapterInterface`, over an `ArrayAdapter`.
//!
//! Upstream: symfony/cache Tests/Fixtures/ExternalAdapter.php

use std::sync::Arc;

use php2rs_rustfony_cache::{ArrayAdapter, CacheItem};
use psr_cache::{CacheItemPoolInterface, Throwable};

/// `class ExternalAdapter implements CacheItemPoolInterface`.
#[derive(Clone)]
pub struct ExternalAdapter {
    cache: Arc<ArrayAdapter>,
}

impl ExternalAdapter {
    /// `new ExternalAdapter($defaultLifetime)`.
    pub fn new(default_lifetime: i64) -> Self {
        Self {
            cache: Arc::new(
                ArrayAdapter::with_options(default_lifetime, true, 0.0, 0, None).unwrap(),
            ),
        }
    }
}

impl CacheItemPoolInterface for ExternalAdapter {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        self.cache.get_item(key)
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        self.cache.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.cache.has_item(key)
    }

    fn clear(&self) -> bool {
        self.cache.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.cache.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.cache.delete_items(keys)
    }

    fn save(&self, item: &CacheItem) -> bool {
        self.cache.save(item)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.cache.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.cache.commit()
    }
}
