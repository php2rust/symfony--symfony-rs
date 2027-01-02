//! `AdapterInterface` and `TagAwareAdapterInterface`: the component's
//! PSR-6 pools, which make [`CacheItem`]s and clear by key prefix.
//!
//! Upstream: symfony/cache Adapter/AdapterInterface.php Adapter/TagAwareAdapterInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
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

    /// `$pool->reset($shutdown)`, called on the pool itself: a pool whose
    /// `reset()` has no argument ignores the flag.
    fn reset_pool_with(&self, _shutdown: bool) {
        self.reset_pool();
    }

    /// `$pool instanceof ShutdownInterface` (symfony/service-contracts).
    /// The component's own pools are not: a container resets them on their
    /// own, so the pools that wrap them do not forward the flag.
    fn is_shutdown_aware_pool(&self) -> bool {
        false
    }

    /// `$pool instanceof NamespacedPoolInterface`.
    fn is_namespaced_pool(&self) -> bool {
        self.with_sub_namespace_pool(b"x").is_some()
    }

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

    fn reset_pool_with(&self, shutdown: bool) {
        self.0.reset_pool_with(shutdown);
    }

    fn is_shutdown_aware_pool(&self) -> bool {
        self.0.is_shutdown_aware_pool()
    }

    fn is_namespaced_pool(&self) -> bool {
        self.0.is_namespaced_pool()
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

/// `reset($shutdown)` of a pool that wraps `pool`: the flag goes only to a
/// `ShutdownInterface`.
pub(crate) fn forward_reset<P: AdapterInterface + ?Sized>(pool: &P, shutdown: bool) {
    if pool.is_shutdown_aware_pool() {
        pool.reset_pool_with(shutdown);
    } else {
        pool.reset_pool();
    }
}

/// The PHP methods [`call_pool_method`] calls by name.
pub(crate) fn pool_methods() -> Vec<String> {
    [
        "clear",
        "commit",
        "deleteItem",
        "deleteItems",
        "hasItem",
        "prune",
        "reset",
        "withSubNamespace",
    ]
    .iter()
    .chain(&crate::object_methods::CONTRACT_METHODS)
    .map(|&method| method.to_owned())
    .collect()
}

/// A pool of an application as a PHP object (a container service): what a
/// constructor of the class registry gives for a class of its own, so that
/// the pools of this crate can wrap the service.
pub struct AdapterObject(pub Arc<dyn AdapterInterface>, String);

impl AdapterObject {
    /// `pool` as an object of its class ([`AdapterInterface::debug_type`]).
    pub fn new(pool: Arc<dyn AdapterInterface>) -> Self {
        let class = pool.debug_type();
        Self(pool, class)
    }
}

impl std::fmt::Debug for AdapterObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("AdapterObject").field(&self.1).finish()
    }
}

impl php2rs_compatibility_tools::value::PhpObject for AdapterObject {
    fn class(&self) -> &str {
        &self.1
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        pool_methods()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        call_pool_method(&*self.0, name, arguments)
    }
}

/// `$pool->$name(...$arguments)` on a pool that is a PHP object (a
/// container service); `None` for another method.
pub(crate) fn call_pool_method(
    pool: &dyn AdapterInterface,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
    let thrown = |e: Throwable| crate::abstract_adapter::to_thrown(&e);
    let string = |i: usize| -> Vec<u8> {
        arguments
            .get(i)
            .and_then(Value::to_php_string)
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
    };
    Some(match name.to_ascii_lowercase().as_str() {
        "clear" => Ok(Value::Bool(pool.clear_prefix(&string(0)))),
        "commit" => Ok(Value::Bool(pool.commit())),
        "prune" => Ok(Value::Bool(pool.prune_pool().unwrap_or(false))),
        "reset" => {
            match arguments.first() {
                Some(shutdown) => pool.reset_pool_with(shutdown.is_truthy()),
                None => pool.reset_pool(),
            }
            Ok(Value::Null)
        }
        "hasitem" => pool.has_item(&string(0)).map(Value::Bool).map_err(thrown),
        "deleteitem" => pool
            .delete_item(&string(0))
            .map(Value::Bool)
            .map_err(thrown),
        "deleteitems" => {
            let keys: Vec<Vec<u8>> = match arguments.first() {
                Some(Value::Array(keys)) => keys
                    .values()
                    .map(|k| k.to_php_string().unwrap_or_default().as_bytes().to_vec())
                    .collect(),
                _ => Vec::new(),
            };
            let keys: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
            pool.delete_items(&keys).map(Value::Bool).map_err(thrown)
        }
        _ => return crate::object_methods::call_contract_method(pool, name, arguments),
    })
}
