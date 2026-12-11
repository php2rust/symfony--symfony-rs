//! `AdapterInterface` and `TagAwareAdapterInterface`: the component's
//! PSR-6 pools, which make [`CacheItem`]s and clear by key prefix.
//!
//! Upstream: symfony/cache Adapter/AdapterInterface.php Adapter/TagAwareAdapterInterface.php

use std::sync::Arc;

use psr_cache::{CacheItemPoolInterface, Throwable};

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
}

/// `TagAwareAdapterInterface`: an adapter that invalidates by tag.
pub trait TagAwareAdapterInterface: AdapterInterface {
    /// `invalidateTags($tags)`: invalidates the items with any of the
    /// tags; `true` on success.
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable>;
}
