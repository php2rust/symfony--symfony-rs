//! Port of Symfony\Component\Cache\Adapter\TraceableAdapter.php and
//! TraceableTagAwareAdapter.php: a pool that records each call to the
//! pool it wraps (a [`TraceableAdapterEvent`]: the method, its start and
//! end times, its result, and the hits and misses), for the cache data
//! collector.
//!
//! `$disabled` is a closure that, when it returns `true`, makes the calls
//! go to the pool without a record. The clones `withSubNamespace()` makes
//! share the calls, as upstream's reference does. An event's `result` is
//! the PHP value upstream stores (`array|bool`). `getItems()` records its
//! hits and misses at once, not while the caller reads the items.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/TraceableAdapter.php Adapter/TraceableTagAwareAdapter.php Internal/TraceableAdapterCallback.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use symfony_cache_contracts::{
    CACHE_INTERFACE, CacheInterface, Callback, NAMESPACED_POOL_INTERFACE, NamespacedPoolInterface,
    TagAwareCacheInterface,
};

use crate::adapter::forward_reset;
use crate::cache_item::{CacheItem, microtime};
use crate::exception::{Exception, Kind};
use crate::{AdapterInterface, PruneableInterface, ResettableInterface, TagAwareAdapterInterface};

/// `?\Closure $disabled`.
pub type Disabled = Arc<dyn Fn() -> bool + Send + Sync>;

/// `class TraceableAdapterEvent`: one call to the pool.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceableAdapterEvent {
    /// The method.
    pub name: String,
    /// `microtime(true)` when the call started.
    pub start: f64,
    /// `microtime(true)` when it ended; `None` (PHP's unset property)
    /// while the call runs.
    pub end: Option<f64>,
    /// What the call gave: by key, or a `bool`.
    pub result: Value,
    pub hits: i64,
    pub misses: i64,
    /// The sub-namespace of the pool, `"$namespace:"` for each level.
    pub namespace: Vec<u8>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn key(key: &[u8]) -> Key {
    Key::from_bytes(key)
}

fn keyed(key_bytes: &[u8], value: Value) -> Value {
    let mut result = PhpArray::new();
    result.insert(key(key_bytes), value);
    Value::Array(result)
}

/// `class TraceableAdapter`.
pub struct TraceableAdapter {
    pool: Arc<dyn AdapterInterface>,
    disabled: Option<Disabled>,
    namespace: Vec<u8>,
    calls: Arc<Mutex<Vec<TraceableAdapterEvent>>>,
}

impl fmt::Debug for TraceableAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(Self::CLASS)
            .field("pool", &self.pool.debug_type())
            .finish_non_exhaustive()
    }
}

impl TraceableAdapter {
    /// `TraceableAdapter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Adapter\\TraceableAdapter";

    /// `new TraceableAdapter($pool, $disabled)`.
    pub fn new(pool: Arc<dyn AdapterInterface>, disabled: Option<Disabled>) -> Self {
        Self {
            pool,
            disabled,
            namespace: Vec::new(),
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// `getCalls()`.
    pub fn get_calls(&self) -> Vec<TraceableAdapterEvent> {
        lock(&self.calls).clone()
    }

    /// `clearCalls()`.
    pub fn clear_calls(&self) {
        lock(&self.calls).clear();
    }

    /// `getPool()`.
    pub fn get_pool(&self) -> &Arc<dyn AdapterInterface> {
        &self.pool
    }

    fn is_disabled(&self) -> bool {
        self.disabled.as_ref().is_some_and(|disabled| disabled())
    }

    /// `start($name)`, then the call, then `$event->end`: the call gives
    /// its result and the event to record.
    fn trace<T>(&self, name: &str, call: impl FnOnce(&mut TraceableAdapterEvent) -> T) -> T {
        let mut event = TraceableAdapterEvent {
            name: name.to_owned(),
            start: microtime(),
            end: None,
            result: Value::Null,
            hits: 0,
            misses: 0,
            namespace: self.namespace.clone(),
        };
        let index = {
            let mut calls = lock(&self.calls);
            calls.push(event.clone());
            calls.len() - 1
        };
        let result = call(&mut event);
        event.end = Some(microtime());
        if let Some(slot) = lock(&self.calls).get_mut(index) {
            *slot = event;
        }
        result
    }

    /// A call that records `$event->result[$key] = <bool result>`.
    fn trace_keyed(
        &self,
        name: &str,
        key_bytes: &[u8],
        call: impl FnOnce() -> Result<bool, Throwable>,
    ) -> Result<bool, Throwable> {
        self.trace(name, |event| {
            let result = call();
            if let Ok(ok) = &result {
                event.result = keyed(key_bytes, Value::Bool(*ok));
            }
            result
        })
    }

    /// A call that records `$event->result = <bool result>`.
    fn trace_bool(&self, name: &str, call: impl FnOnce() -> bool) -> bool {
        self.trace(name, |event| {
            let ok = call();
            event.result = Value::Bool(ok);
            ok
        })
    }
}

impl CacheItemPoolInterface for TraceableAdapter {
    type Item = CacheItem;

    fn get_item(&self, key_bytes: &[u8]) -> Result<CacheItem, Throwable> {
        if self.is_disabled() {
            return self.pool.get_item(key_bytes);
        }
        self.trace("getItem", |event| {
            let item = self.pool.get_item(key_bytes)?;
            event.result = keyed(key_bytes, Value::Bool(item.is_hit()));
            if item.is_hit() {
                event.hits += 1;
            } else {
                event.misses += 1;
            }
            Ok(item)
        })
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        if self.is_disabled() {
            return self.pool.get_items(keys);
        }
        self.trace("getItems", |event| {
            let items = self.pool.get_items(keys)?;
            let mut result = PhpArray::new();
            for item in &items {
                result.insert(key(item.get_key()), Value::Bool(item.is_hit()));
                if item.is_hit() {
                    event.hits += 1;
                } else {
                    event.misses += 1;
                }
            }
            event.result = Value::Array(result);
            Ok(items)
        })
    }

    fn has_item(&self, key_bytes: &[u8]) -> Result<bool, Throwable> {
        if self.is_disabled() {
            return self.pool.has_item(key_bytes);
        }
        self.trace_keyed("hasItem", key_bytes, || self.pool.has_item(key_bytes))
    }

    fn clear(&self) -> bool {
        self.clear_prefix(b"")
    }

    fn delete_item(&self, key_bytes: &[u8]) -> Result<bool, Throwable> {
        if self.is_disabled() {
            return self.pool.delete_item(key_bytes);
        }
        self.trace_keyed("deleteItem", key_bytes, || self.pool.delete_item(key_bytes))
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        if self.is_disabled() {
            return self.pool.delete_items(keys);
        }
        self.trace("deleteItems", |event| {
            let list: PhpArray = keys
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    (
                        Key::Int(i64::try_from(i).unwrap_or(i64::MAX)),
                        Value::String(PhpString::from(k.to_vec())),
                    )
                })
                .collect();
            let mut result = PhpArray::new();
            result.insert("keys", Value::Array(list));
            event.result = Value::Array(result.clone());
            let deleted = self.pool.delete_items(keys)?;
            result.insert("result", Value::Bool(deleted));
            event.result = Value::Array(result);
            Ok(deleted)
        })
    }

    fn save(&self, item: &CacheItem) -> bool {
        if self.is_disabled() {
            return self.pool.save(item);
        }
        self.trace("save", |event| {
            let saved = self.pool.save(item);
            event.result = keyed(item.get_key(), Value::Bool(saved));
            saved
        })
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        if self.is_disabled() {
            return self.pool.save_deferred(item);
        }
        self.trace("saveDeferred", |event| {
            let saved = self.pool.save_deferred(item);
            event.result = keyed(item.get_key(), Value::Bool(saved));
            saved
        })
    }

    fn commit(&self) -> bool {
        if self.is_disabled() {
            return self.pool.commit();
        }
        self.trace_bool("commit", || self.pool.commit())
    }
}

impl AdapterInterface for TraceableAdapter {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        if self.is_disabled() {
            return self.pool.clear_prefix(prefix);
        }
        self.trace_bool("clear", || self.pool.clear_prefix(prefix))
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn prune_pool(&self) -> Option<bool> {
        Some(self.prune())
    }

    fn reset_pool(&self) {
        self.reset();
    }

    fn reset_pool_with(&self, shutdown: bool) {
        self.reset_with(shutdown);
    }

    fn is_namespaced_pool(&self) -> bool {
        true
    }

    fn with_sub_namespace_pool(
        &self,
        namespace: &[u8],
    ) -> Option<Result<Arc<dyn AdapterInterface>, Throwable>> {
        Some(
            self.with_sub_namespace(namespace)
                .map(|pool| Arc::new(pool) as Arc<dyn AdapterInterface>),
        )
    }

    fn as_cache(&self) -> Option<&dyn CacheInterface<Item = CacheItem>> {
        Some(self)
    }
}

impl CacheInterface for TraceableAdapter {
    type Item = CacheItem;

    /// `get()`. Errs with a `BadMethodCallException` when the pool is not
    /// a `CacheInterface`.
    fn get(
        &self,
        key_bytes: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        let Some(pool) = self.pool.as_cache() else {
            return Err(Exception::new(
                Kind::BadMethodCall,
                format!(
                    "Cannot call \"{}::get()\": this class doesn't implement \"{CACHE_INTERFACE}\".",
                    self.pool.debug_type()
                ),
            )
            .thrown());
        };
        if self.is_disabled() {
            return pool.get(key_bytes, callback, beta, metadata);
        }
        let is_hit = std::cell::Cell::new(true);
        let mut wrapped = |item: &mut CacheItem, save: &mut bool| {
            is_hit.set(item.is_hit());
            callback(item, save)
        };
        self.trace("get", |event| {
            let value = pool.get(key_bytes, &mut wrapped, beta, metadata)?;
            event.result = keyed(key_bytes, Value::from(value.debug_type()));
            if is_hit.get() {
                event.hits += 1;
            } else {
                event.misses += 1;
            }
            Ok(value)
        })
    }

    fn delete(&self, key_bytes: &[u8]) -> Result<bool, Throwable> {
        if self.is_disabled() {
            return self.pool.delete_item(key_bytes);
        }
        self.trace_keyed("delete", key_bytes, || self.pool.delete_item(key_bytes))
    }
}

impl NamespacedPoolInterface for TraceableAdapter {
    /// `withSubNamespace($namespace)`: a clone over the pool's
    /// sub-namespace that records to the same calls. Errs with a
    /// `BadMethodCallException` when the pool has no namespaces.
    fn with_sub_namespace(&self, namespace: &[u8]) -> Result<Self, Throwable> {
        let Some(pool) = self.pool.with_sub_namespace_pool(namespace) else {
            return Err(Exception::new(
                Kind::BadMethodCall,
                format!(
                    "Cannot call \"{}::withSubNamespace()\": this class doesn't implement \"{NAMESPACED_POOL_INTERFACE}\".",
                    self.pool.debug_type()
                ),
            )
            .thrown());
        };
        CacheItem::validate_key_bytes(namespace)?;
        let mut prefix = self.namespace.clone();
        prefix.extend_from_slice(namespace);
        prefix.push(b':');
        Ok(Self {
            pool: pool?,
            disabled: self.disabled.clone(),
            namespace: prefix,
            calls: Arc::clone(&self.calls),
        })
    }
}

impl PruneableInterface for TraceableAdapter {
    /// `prune()`: `false` when the pool cannot prune.
    fn prune(&self) -> bool {
        let Some(pruned) = self.pool.prune_pool() else {
            return false;
        };
        if self.is_disabled() {
            return pruned;
        }
        self.trace_bool("prune", || pruned)
    }
}

impl ResettableInterface for TraceableAdapter {
    fn reset(&self) {
        self.reset_with(false);
    }

    /// `reset($shutdown)`: resets the pool and forgets the calls.
    fn reset_with(&self, shutdown: bool) {
        forward_reset(&*self.pool, shutdown);
        self.clear_calls();
    }
}

/// `class TraceableTagAwareAdapter`: a [`TraceableAdapter`] over a
/// tag-aware pool, which also records `invalidateTags()`.
pub struct TraceableTagAwareAdapter {
    inner: TraceableAdapter,
    pool: Arc<dyn TagAwareAdapterInterface>,
}

impl fmt::Debug for TraceableTagAwareAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(Self::CLASS)
            .field("pool", &self.pool.debug_type())
            .finish_non_exhaustive()
    }
}

impl std::ops::Deref for TraceableTagAwareAdapter {
    type Target = TraceableAdapter;

    fn deref(&self) -> &TraceableAdapter {
        &self.inner
    }
}

impl TraceableTagAwareAdapter {
    /// `TraceableTagAwareAdapter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Adapter\\TraceableTagAwareAdapter";

    /// `new TraceableTagAwareAdapter($pool, $disabled)`.
    pub fn new(pool: Arc<dyn TagAwareAdapterInterface>, disabled: Option<Disabled>) -> Self {
        Self {
            inner: TraceableAdapter::new(Arc::clone(&pool) as Arc<dyn AdapterInterface>, disabled),
            pool,
        }
    }
}

impl CacheItemPoolInterface for TraceableTagAwareAdapter {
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

impl AdapterInterface for TraceableTagAwareAdapter {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        self.inner.clear_prefix(prefix)
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn prune_pool(&self) -> Option<bool> {
        self.inner.prune_pool()
    }

    fn reset_pool(&self) {
        self.inner.reset_pool();
    }

    fn reset_pool_with(&self, shutdown: bool) {
        self.inner.reset_pool_with(shutdown);
    }

    fn is_namespaced_pool(&self) -> bool {
        true
    }

    fn with_sub_namespace_pool(
        &self,
        namespace: &[u8],
    ) -> Option<Result<Arc<dyn AdapterInterface>, Throwable>> {
        Some(
            self.with_sub_namespace(namespace)
                .map(|pool| Arc::new(pool) as Arc<dyn AdapterInterface>),
        )
    }

    fn as_cache(&self) -> Option<&dyn CacheInterface<Item = CacheItem>> {
        Some(self)
    }
}

impl TagAwareAdapterInterface for TraceableTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        if self.inner.is_disabled() {
            return self.pool.invalidate_tags(tags);
        }
        self.inner.trace("invalidateTags", |event| {
            let invalidated = self.pool.invalidate_tags(tags)?;
            event.result = Value::Bool(invalidated);
            Ok(invalidated)
        })
    }
}

impl CacheInterface for TraceableTagAwareAdapter {
    type Item = CacheItem;

    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        self.inner.get(key, callback, beta, metadata)
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.inner.delete(key)
    }
}

impl TagAwareCacheInterface for TraceableTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        TagAwareAdapterInterface::invalidate_tags(self, tags)
    }
}

impl NamespacedPoolInterface for TraceableTagAwareAdapter {
    fn with_sub_namespace(&self, namespace: &[u8]) -> Result<Self, Throwable> {
        let inner = self.inner.with_sub_namespace(namespace)?;
        // a TagAwareAdapter's sub-namespace keeps its tags pool, so the
        // tags are invalidated on the same pool
        Ok(Self {
            inner,
            pool: Arc::clone(&self.pool),
        })
    }
}

impl PruneableInterface for TraceableTagAwareAdapter {
    fn prune(&self) -> bool {
        self.inner.prune()
    }
}

impl ResettableInterface for TraceableTagAwareAdapter {
    fn reset(&self) {
        self.inner.reset();
    }

    fn reset_with(&self, shutdown: bool) {
        self.inner.reset_with(shutdown);
    }
}
