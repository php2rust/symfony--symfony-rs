//! `AdapterInterface` and `TagAwareAdapterInterface`: the component's
//! PSR-6 pools, which make [`CacheItem`]s and clear by key prefix.
//!
//! Upstream: symfony/cache Adapter/AdapterInterface.php Adapter/TagAwareAdapterInterface.php

use std::sync::Arc;

use psr_cache::{CacheItemPoolInterface, Throwable};
use symfony_cache_contracts::CacheInterface;

use crate::cache_item::CacheItem;

/// `AdapterInterface`: a PSR-6 pool of [`CacheItem`]s.
pub trait AdapterInterface: CacheItemPoolInterface<Item = CacheItem> {
    /// `clear($prefix)`: deletes the items whose key starts with `prefix`
    /// (every item for `""`); `true` on success. PSR-6's `clear()` is
    /// `clear_prefix(b"")`.
    fn clear_prefix(&self, prefix: &[u8]) -> bool;

    /// `get_debug_type($pool)`: the pool's class.
    fn debug_type(&self) -> String;

    /// `$pool instanceof PruneableInterface ? $pool->prune() : null`, for
    /// the pools that wrap another one.
    fn prune_pool(&self) -> Option<bool> {
        None
    }

    /// `$pool instanceof ResettableInterface && $pool->reset()`.
    fn reset_pool(&self) {}

    /// `$pool->withSubNamespace($namespace)` when the pool implements
    /// `NamespacedPoolInterface`, else `None`.
    fn with_sub_namespace_pool(
        &self,
        namespace: &[u8],
    ) -> Option<Result<Arc<dyn AdapterInterface>, Throwable>> {
        let _ = namespace;
        None
    }

    /// The pool as a `CacheInterface` (`$pool instanceof CacheInterface`),
    /// else `None`.
    fn as_cache(&self) -> Option<&dyn CacheInterface<Item = CacheItem>> {
        None
    }
}

/// `TagAwareAdapterInterface`: an adapter that invalidates by tag.
pub trait TagAwareAdapterInterface: AdapterInterface {
    /// `invalidateTags($tags)`: invalidates the items with any of the
    /// tags; `true` on success.
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable>;
}

/// A pool shared behind an `Arc`, as an [`AdapterInterface`] itself: the
/// fallback pool a container gives a wrapping pool (`PhpArrayAdapter`).
#[derive(Clone)]
pub struct SharedAdapter(pub Arc<dyn AdapterInterface>);

impl std::fmt::Debug for SharedAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.debug_type())
    }
}

impl CacheItemPoolInterface for SharedAdapter {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        self.0.get_item(key)
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        self.0.get_items(keys)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.0.has_item(key)
    }

    fn clear(&self) -> bool {
        self.0.clear()
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.0.delete_item(key)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.0.delete_items(keys)
    }

    fn save(&self, item: &CacheItem) -> bool {
        self.0.save(item)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.0.save_deferred(item)
    }

    fn commit(&self) -> bool {
        self.0.commit()
    }
}

impl AdapterInterface for SharedAdapter {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        self.0.clear_prefix(prefix)
    }

    fn debug_type(&self) -> String {
        self.0.debug_type()
    }

    fn prune_pool(&self) -> Option<bool> {
        self.0.prune_pool()
    }

    fn reset_pool(&self) {
        self.0.reset_pool();
    }

    fn with_sub_namespace_pool(
        &self,
        namespace: &[u8],
    ) -> Option<Result<Arc<dyn AdapterInterface>, Throwable>> {
        self.0.with_sub_namespace_pool(namespace)
    }

    fn as_cache(&self) -> Option<&dyn CacheInterface<Item = CacheItem>> {
        self.0.as_cache()
    }
}
