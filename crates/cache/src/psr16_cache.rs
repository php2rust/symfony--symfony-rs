//! Port of Symfony\Component\Cache\Psr16Cache.php: turns a PSR-6 pool
//! into a PSR-16 cache (psr/simple-cache's `CacheInterface`).
//!
//! The pool's items are [`CacheItem`]s. Over an `AdapterInterface` pool
//! ([`Psr16Cache::new`]) new items are clones of a prototype (the first
//! item the pool gave, emptied), so `set()` fetches nothing, and
//! `getMultiple()` gives the value with its metadata (a `ValueWrapper`)
//! when the item was computed, as `Psr16Adapter` stores it. Over any
//! other pool ([`Psr16Cache::from_pool`]) items come from `getItem()`.
//!
//! Keys are byte strings here, so `getMultiple()` gives numeric string
//! keys back as strings (upstream's `withRequestedKeys()`) with no more
//! work. The component's exceptions implement psr/cache's and
//! psr/simple-cache's interfaces both, so upstream's catch that turns a
//! PSR-6 exception into an `InvalidArgumentException` keeps them as they
//! are. The keys are checked as with `zend.assertions=1` (PHP's default,
//! and the oracle's).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Psr16Cache.php Traits/ProxyTrait.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::Value;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use psr_simple_cache::{CacheInterface, Throwable, Ttl};
use symfony_cache_contracts::METADATA_CTIME;

use crate::adapter::{AdapterInterface, forward_reset};
use crate::cache_item::CacheItem;
use crate::{PruneableInterface, ResettableInterface};

/// `Psr16Cache::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Psr16Cache";

/// A PSR-6 pool whose items are [`CacheItem`]s.
pub type ItemPool = dyn CacheItemPoolInterface<Item = CacheItem>;

/// `Symfony\Component\Cache\Psr16Cache`.
pub struct Psr16Cache {
    pool: Arc<ItemPool>,
    /// The pool when it is an `AdapterInterface` (`instanceof`).
    adapter: Option<Arc<dyn AdapterInterface>>,
    /// `cacheItemPrototype`: a copy of the first item `get()` fetched,
    /// with a null value.
    prototype: Mutex<Option<CacheItem>>,
}

impl std::fmt::Debug for Psr16Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(CLASS)
            .field("adapter", &self.adapter.as_ref().map(|a| a.debug_type()))
            .finish_non_exhaustive()
    }
}

impl Psr16Cache {
    /// `new Psr16Cache($pool)` over an `AdapterInterface`.
    pub fn new(pool: Arc<dyn AdapterInterface>) -> Self {
        Self {
            pool: Arc::clone(&pool) as Arc<ItemPool>,
            adapter: Some(pool),
            prototype: Mutex::new(None),
        }
    }

    /// `new Psr16Cache($pool)` over a PSR-6 pool that is not an
    /// `AdapterInterface`.
    pub fn from_pool<P>(pool: P) -> Self
    where
        P: CacheItemPoolInterface<Item = CacheItem> + 'static,
    {
        Self {
            pool: Arc::new(pool),
            adapter: None,
            prototype: Mutex::new(None),
        }
    }

    fn prototype(&self) -> MutexGuard<'_, Option<CacheItem>> {
        self.prototype
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `($this->createCacheItem)($key, $value)`: a clone of the
    /// prototype (fetched first by `get()` when there is none yet), a
    /// miss with the key and the value; `None` when the pool is not an
    /// `AdapterInterface`.
    fn create_cache_item(&self, key: &[u8], value: Value) -> Result<Option<CacheItem>, Throwable> {
        if self.adapter.is_none() {
            return Ok(None);
        }
        if self.prototype().is_none() {
            self.get(key, Value::Null)?;
        }
        let Some(mut item) = self.prototype().clone() else {
            return Ok(None);
        };
        CacheItem::validate_key_bytes(key)?;
        item.pool_hash = None;
        item.inner_item = None;
        key.clone_into(&mut item.key);
        item.value = Value::Null;
        item.is_hit = false;
        item.set(value);
        Ok(Some(item))
    }

    /// The item for `set()`/`setMultiple()`: a clone of the prototype, or
    /// `getItem($key)->set($value)`.
    fn item(&self, key: &[u8], value: Value) -> Result<CacheItem, Throwable> {
        if let Some(item) = self.create_cache_item(key, value.clone())? {
            return Ok(item);
        }
        let mut item = self.pool.get_item(key)?;
        item.set(value);
        Ok(item)
    }
}

/// `(self::$packCacheItem)($item)`: the value, or a `ValueWrapper` with
/// its metadata when the item was computed (`METADATA_CTIME` is set).
fn pack_cache_item(item: &CacheItem) -> Value {
    let metadata = item.metadata.get();
    if metadata.get(&METADATA_CTIME.into()).is_none() {
        return item.value.clone();
    }
    let mut item = item.clone();
    item.new_metadata = metadata;
    item.pack()
}

/// psr/simple-cache's TTL as psr/cache's.
const fn ttl(ttl: Ttl) -> psr_cache::Ttl {
    match ttl {
        Ttl::Seconds(seconds) => psr_cache::Ttl::Seconds(seconds),
        Ttl::Interval(interval) => psr_cache::Ttl::Interval(interval),
    }
}

impl CacheInterface for Psr16Cache {
    fn get(&self, key: &[u8], default: Value) -> Result<Value, Throwable> {
        let item = self.pool.get_item(key)?;
        {
            let mut prototype = self.prototype();
            if prototype.is_none() {
                let mut copy = item.clone();
                copy.set(Value::Null);
                *prototype = Some(copy);
            }
        }
        Ok(if item.is_hit() { item.get() } else { default })
    }

    fn set(&self, key: &[u8], value: Value, ttl: Option<Ttl>) -> Result<bool, Throwable> {
        let mut item = self.item(key, value)?;
        if let Some(time) = ttl {
            item.expires_after(Some(self::ttl(time)));
        }
        Ok(self.pool.save(&item))
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.pool.delete_item(key)
    }

    fn clear(&self) -> bool {
        self.pool.clear()
    }

    fn get_multiple(
        &self,
        keys: &[&[u8]],
        default: Value,
    ) -> Result<Vec<(Vec<u8>, Value)>, Throwable> {
        let items = self.pool.get_items(keys)?;
        let adapter = self.adapter.is_some();
        Ok(items
            .into_iter()
            .map(|item| {
                let value = match (item.is_hit(), adapter) {
                    (false, _) => default.clone(),
                    (true, true) => pack_cache_item(&item),
                    (true, false) => item.get(),
                };
                (item.get_key().to_vec(), value)
            })
            .collect())
    }

    fn set_multiple(&self, values: &[(&[u8], Value)], ttl: Option<Ttl>) -> Result<bool, Throwable> {
        let mut items: IndexMap<Vec<u8>, CacheItem> = IndexMap::new();
        if self.adapter.is_some() {
            for (key, value) in values {
                items.insert(key.to_vec(), self.item(key, value.clone())?);
            }
        } else {
            // `$this->pool->getItems(array_keys($values))`, then each item
            // gets its value (the last one of a key, as in a PHP array).
            let keys: Vec<&[u8]> = values.iter().map(|(key, _)| *key).collect();
            for mut item in self.pool.get_items(&keys)? {
                if let Some((_, value)) =
                    values.iter().rev().find(|(key, _)| *key == item.get_key())
                {
                    item.set(value.clone());
                }
                items.insert(item.get_key().to_vec(), item);
            }
        }
        let mut ok = true;
        for item in items.values_mut() {
            if let Some(time) = ttl {
                item.expires_after(Some(self::ttl(time)));
            }
            ok = self.pool.save_deferred(item) && ok;
        }
        Ok(self.pool.commit() && ok)
    }

    fn delete_multiple(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.pool.delete_items(keys)
    }

    fn has(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.pool.has_item(key)
    }
}

impl PruneableInterface for Psr16Cache {
    /// `ProxyTrait::prune()`: `$this->pool instanceof PruneableInterface
    /// && $this->pool->prune()`.
    fn prune(&self) -> bool {
        self.adapter
            .as_ref()
            .and_then(|pool| pool.prune_pool())
            .unwrap_or(false)
    }
}

impl ResettableInterface for Psr16Cache {
    fn reset(&self) {
        self.reset_with(false);
    }

    /// `ProxyTrait::reset($shutdown)`: resets the pool when it is
    /// resettable.
    fn reset_with(&self, shutdown: bool) {
        if let Some(pool) = &self.adapter {
            forward_reset(&**pool, shutdown);
        }
    }
}
