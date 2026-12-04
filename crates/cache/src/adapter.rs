//! `AdapterInterface` and `TagAwareAdapterInterface`: the component's
//! PSR-6 pools, which make [`CacheItem`]s and clear by key prefix.
//!
//! Upstream: symfony/cache Adapter/AdapterInterface.php Adapter/TagAwareAdapterInterface.php

use psr_cache::{CacheItemPoolInterface, Throwable};

use crate::cache_item::CacheItem;

/// `AdapterInterface`: a PSR-6 pool of [`CacheItem`]s.
pub trait AdapterInterface: CacheItemPoolInterface<Item = CacheItem> {
    /// `clear($prefix)`: deletes the items whose key starts with `prefix`
    /// (every item for `""`); `true` on success. PSR-6's `clear()` is
    /// `clear_prefix(b"")`.
    fn clear_prefix(&self, prefix: &[u8]) -> bool;
}

/// `TagAwareAdapterInterface`: an adapter that invalidates by tag.
pub trait TagAwareAdapterInterface: AdapterInterface {
    /// `invalidateTags($tags)`: invalidates the items with any of the
    /// tags; `true` on success.
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable>;
}
