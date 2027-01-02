//! Port of Symfony\Component\Cache\Adapter\ProxyAdapter.php: a pool over
//! any PSR-6 pool, which it gives [`CacheItem`]s, with an optional
//! namespace that prefixes the keys (or the inner pool's sub-namespace,
//! when that pool has namespaces).
//!
//! The inner pool is an [`AdapterInterface`] ([`ProxyAdapter::new`]) or any
//! other PSR-6 pool ([`ProxyAdapter::from_pool`]); its items are kept
//! behind the [`InnerItem`] trait, the type-erased `CacheItemInterface`
//! that `CacheItem::$innerItem` holds. `spl_object_id($pool)` is the
//! address of the shared inner pool. The two bound closures are
//! functions. Each item of the inner pool is a copy here, so the copy the
//! proxy keeps in its item is the one it saves again.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/ProxyAdapter.php Traits/ProxyTrait.php

use std::any::Any;
use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use symfony_cache_contracts::{CacheInterface, Callback, NamespacedPoolInterface};

use crate::adapter::{SharedAdapter, forward_reset};
use crate::cache_item::{CacheItem, PoolHash, expiry_date, microtime};
use crate::{AdapterInterface, PruneableInterface, ResettableInterface, contracts_trait};

/// The item of the pool a [`ProxyAdapter`] wraps: a `CacheItemInterface`
/// of any type.
pub trait InnerItem: Any + Send + Sync + fmt::Debug {
    /// `getKey()`.
    fn key(&self) -> &[u8];

    /// `get()`.
    fn value(&self) -> Value;

    /// `isHit()`.
    fn hit(&self) -> bool;

    /// `set($value)`.
    fn set_value(&mut self, value: Value);

    /// `expiresAt($expiration)`.
    fn set_expires_at(&mut self, expiration: Option<&DateTimeImmutable>);

    /// A copy of the item.
    fn clone_box(&self) -> Box<dyn InnerItem>;

    /// The item, for a downcast to its type.
    fn as_any(&self) -> &dyn Any;
}

impl<T> InnerItem for T
where
    T: CacheItemInterface + Clone + fmt::Debug + Send + Sync + 'static,
{
    fn key(&self) -> &[u8] {
        self.get_key()
    }

    fn value(&self) -> Value {
        self.get()
    }

    fn hit(&self) -> bool {
        self.is_hit()
    }

    fn set_value(&mut self, value: Value) {
        self.set(value);
    }

    fn set_expires_at(&mut self, expiration: Option<&DateTimeImmutable>) {
        self.expires_at(expiration);
    }

    fn clone_box(&self) -> Box<dyn InnerItem> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// A PSR-6 pool whose items are [`InnerItem`]s.
trait InnerPool: Send + Sync {
    fn get_item(&self, key: &[u8]) -> Result<Box<dyn InnerItem>, Throwable>;
    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<Box<dyn InnerItem>>, Throwable>;
    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable>;
    fn clear(&self) -> bool;
    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable>;
    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable>;
    /// `save()` or `saveDeferred()`: `false` for an item of another type.
    fn save(&self, item: &dyn InnerItem, deferred: bool) -> bool;
    fn commit(&self) -> bool;
}

/// A PSR-6 pool as an [`InnerPool`].
struct Psr6<P>(P);

impl<P> InnerPool for Psr6<P>
where
    P: CacheItemPoolInterface,
    P::Item: Clone + fmt::Debug + Send + Sync + 'static,
{
    fn get_item(&self, key: &[u8]) -> Result<Box<dyn InnerItem>, Throwable> {
        Ok(Box::new(self.0.get_item(key)?))
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<Box<dyn InnerItem>>, Throwable> {
        Ok(self
            .0
            .get_items(keys)?
            .into_iter()
            .map(|item| Box::new(item) as Box<dyn InnerItem>)
            .collect())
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

    fn save(&self, item: &dyn InnerItem, deferred: bool) -> bool {
        let Some(item) = item.as_any().downcast_ref::<P::Item>() else {
            return false;
        };
        if deferred {
            self.0.save_deferred(item)
        } else {
            self.0.save(item)
        }
    }

    fn commit(&self) -> bool {
        self.0.commit()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$createCacheItem($key, $innerItem, $poolHash)`.
fn create_cache_item(
    key: &[u8],
    inner: Option<Box<dyn InnerItem>>,
    pool_hash: &PoolHash,
) -> CacheItem {
    let mut item = CacheItem::with_key(key);
    let Some(mut inner) = inner else {
        return item;
    };
    item.value = inner.value();
    item.is_hit = inner.hit();
    item.pool_hash = Some(pool_hash.clone());
    if !item.unpack()
        && let Some(cache_item) = inner.as_any().downcast_ref::<CacheItem>()
    {
        item.metadata = cache_item.metadata.get().into();
    }
    inner.set_value(Value::Null);
    item.inner_item = Some(Arc::from(inner));
    item
}

/// `$setInnerItem($innerItem, $item, $expiry)`.
/// `spl_object_id($pool).':'.$namespace`.
fn pool_hash<T: ?Sized>(pool: &Arc<T>, namespace: &[u8]) -> PoolHash {
    (Arc::as_ptr(pool).cast::<()>().addr(), Arc::from(namespace))
}

/// `preg_match('/^\.[.\d]/', $key)`: whether the key starts like the prefix
/// of a sub-namespace (`.<length>.`).
pub(crate) fn looks_like_sub_namespace(key: &[u8]) -> bool {
    matches!(key, [b'.', b'.' | b'0'..=b'9', ..])
}

fn set_inner_item(inner: &mut dyn InnerItem, item: &CacheItem, expiry: Option<f64>) {
    inner.set_value(item.pack());
    let date = expiry
        .or(item.expiry)
        .filter(|&expiry| expiry != 0.0)
        .and_then(expiry_date);
    inner.set_expires_at(date.as_ref());
}

/// `class ProxyAdapter`.
pub struct ProxyAdapter {
    pool: Arc<dyn InnerPool>,
    /// The pool when it is an `AdapterInterface` (`instanceof`).
    adapter: Option<Arc<dyn AdapterInterface>>,
    namespace: Vec<u8>,
    /// `$this->pool instanceof NamespacedPoolInterface`.
    namespaced: bool,
    pool_hash: PoolHash,
    default_lifetime: i64,
    /// `$this->computing` (`ContractsTrait`).
    computing: Mutex<HashSet<Vec<u8>>>,
}

impl fmt::Debug for ProxyAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(Self::CLASS)
            .field("namespace", &String::from_utf8_lossy(&self.namespace))
            .finish_non_exhaustive()
    }
}

impl ProxyAdapter {
    /// `ProxyAdapter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Adapter\\ProxyAdapter";

    /// `new ProxyAdapter($pool, $namespace, $defaultLifetime)` over an
    /// `AdapterInterface`: a namespace becomes the pool's sub-namespace
    /// when it has namespaces. Errs with an `InvalidArgumentException`
    /// for a namespace with a reserved character.
    pub fn new(
        pool: Arc<dyn AdapterInterface>,
        namespace: &[u8],
        default_lifetime: i64,
    ) -> Result<Self, Throwable> {
        let (pool, namespace) = if namespace.is_empty() {
            (pool, Vec::new())
        } else if let Some(sub) = pool.with_sub_namespace_pool(namespace) {
            (sub?, Vec::new())
        } else {
            CacheItem::validate_key_bytes(namespace)?;
            (pool, namespace.to_vec())
        };
        let pool_hash = pool_hash(&pool, &namespace);
        Ok(Self {
            namespaced: pool.is_namespaced_pool(),
            pool: Arc::new(Psr6(SharedAdapter(Arc::clone(&pool)))),
            adapter: Some(pool),
            namespace,
            pool_hash,
            default_lifetime,
            computing: Mutex::new(HashSet::new()),
        })
    }

    /// `new ProxyAdapter($pool, $namespace, $defaultLifetime)` over a
    /// PSR-6 pool that is not an `AdapterInterface`.
    pub fn from_pool<P>(pool: P, namespace: &[u8], default_lifetime: i64) -> Result<Self, Throwable>
    where
        P: CacheItemPoolInterface + 'static,
        P::Item: Clone + fmt::Debug + Send + Sync + 'static,
    {
        if !namespace.is_empty() {
            CacheItem::validate_key_bytes(namespace)?;
        }
        let pool: Arc<dyn InnerPool> = Arc::new(Psr6(pool));
        let pool_hash = pool_hash(&pool, namespace);
        Ok(Self {
            namespaced: false,
            pool,
            adapter: None,
            namespace: namespace.to_vec(),
            pool_hash,
            default_lifetime,
            computing: Mutex::new(HashSet::new()),
        })
    }

    /// `getId($key)`.
    fn get_id(&self, key: &[u8]) -> Result<Vec<u8>, Throwable> {
        CacheItem::validate_key_bytes(key)?;
        // Keys that start like a sub-namespace get one more dot
        let dot: &[u8] = if !self.namespaced && looks_like_sub_namespace(key) {
            b"."
        } else {
            b""
        };
        Ok([self.namespace.as_slice(), dot, key].concat())
    }

    /// `doSave($item, $method)`.
    fn expiry(&self, item: &CacheItem) -> Option<f64> {
        #[expect(clippy::cast_precision_loss, reason = "PHP adds an int to a float")]
        match item.expiry {
            None if 0 < self.default_lifetime => Some(microtime() + self.default_lifetime as f64),
            expiry => expiry,
        }
    }

    fn do_save(&self, item: &CacheItem, deferred: bool) -> bool {
        let expiry = self.expiry(item);
        let Ok(key) = self.get_id(&item.key) else {
            return false;
        };
        let mut inner = match &item.inner_item {
            Some(inner) if item.pool_hash.as_ref() == Some(&self.pool_hash) => inner.clone_box(),
            // this is an optimization specific for AdapterInterface
            // implementations so we can save a round-trip to the backend
            // by just creating a new item
            _ if self.adapter.is_some() => {
                Box::new(create_cache_item(&key, None, &self.pool_hash)) as Box<dyn InnerItem>
            }
            _ => match self.pool.get_item(&key) {
                Ok(inner) => inner,
                Err(_) => return false,
            },
        };
        set_inner_item(inner.as_mut(), item, expiry);
        self.pool.save(inner.as_ref(), deferred)
    }

    fn generate_items(&self, items: Vec<Box<dyn InnerItem>>) -> Vec<CacheItem> {
        items
            .into_iter()
            .map(|item| {
                let mut key = item.key().get(self.namespace.len()..).unwrap_or_default();
                if !self.namespaced && key.starts_with(b"..") {
                    key = &key[1..];
                }
                let key = key.to_vec();
                create_cache_item(&key, Some(item), &self.pool_hash)
            })
            .collect()
    }

    fn ids(&self, keys: &[&[u8]]) -> Result<Vec<Vec<u8>>, Throwable> {
        keys.iter().map(|key| self.get_id(key)).collect()
    }
}

impl CacheItemPoolInterface for ProxyAdapter {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        let item = self.pool.get_item(&self.get_id(key)?)?;
        Ok(create_cache_item(key, Some(item), &self.pool_hash))
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        let ids = self.ids(keys)?;
        let ids: Vec<&[u8]> = ids.iter().map(Vec::as_slice).collect();
        Ok(self.generate_items(self.pool.get_items(&ids)?))
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.pool.has_item(&self.get_id(key)?)
    }

    fn clear(&self) -> bool {
        self.clear_prefix(b"")
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.pool.delete_item(&self.get_id(key)?)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        let ids = self.ids(keys)?;
        let ids: Vec<&[u8]> = ids.iter().map(Vec::as_slice).collect();
        self.pool.delete_items(&ids)
    }

    fn save(&self, item: &CacheItem) -> bool {
        self.do_save(item, false)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.do_save(item, true)
    }

    fn commit(&self) -> bool {
        self.pool.commit()
    }
}

impl AdapterInterface for ProxyAdapter {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        match &self.adapter {
            Some(adapter) => adapter.clear_prefix(&[self.namespace.as_slice(), prefix].concat()),
            None => self.pool.clear(),
        }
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

impl CacheInterface for ProxyAdapter {
    type Item = CacheItem;

    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        let Some(pool) = self.adapter.as_ref().and_then(|pool| pool.as_cache()) else {
            return contracts_trait::do_get(
                self,
                Self::CLASS,
                &self.computing,
                None,
                key,
                callback,
                beta,
                metadata,
                None,
            );
        };
        pool.get(
            &self.get_id(key)?,
            &mut |inner: &mut CacheItem, save: &mut bool| {
                let mut item =
                    create_cache_item(key, Some(Box::new(inner.clone())), &self.pool_hash);
                inner.value = Value::Null;
                let value = callback(&mut item, save)?;
                item.value = value.clone();
                set_inner_item(inner, &item, self.expiry(&item));
                Ok(value)
            },
            beta,
            metadata,
        )
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_item(key)
    }
}

impl NamespacedPoolInterface for ProxyAdapter {
    /// `withSubNamespace($namespace)`: the inner pool's sub-namespace, or
    /// a longer key prefix.
    fn with_sub_namespace(&self, namespace: &[u8]) -> Result<Self, Throwable> {
        let sub = match &self.adapter {
            Some(adapter) => adapter.with_sub_namespace_pool(namespace).transpose()?,
            None => None,
        };
        let computing = Mutex::new(lock(&self.computing).clone());
        if let Some(sub) = sub {
            return Ok(Self {
                namespaced: sub.is_namespaced_pool(),
                pool_hash: pool_hash(&sub, &self.namespace),
                pool: Arc::new(Psr6(SharedAdapter(Arc::clone(&sub)))),
                adapter: Some(sub),
                namespace: self.namespace.clone(),
                default_lifetime: self.default_lifetime,
                computing,
            });
        }
        CacheItem::validate_key_bytes(namespace)?;
        // Keys can contain any separator that the pool accepts, so sub-namespaces are prefixed with a dot and their length
        let length = format!(".{}.", namespace.len());
        let namespace = [&self.namespace, length.as_bytes(), namespace, b"_"].concat();
        Ok(Self {
            pool: Arc::clone(&self.pool),
            adapter: self.adapter.clone(),
            pool_hash: (self.pool_hash.0, Arc::from(namespace.as_slice())),
            namespace,
            namespaced: self.namespaced,
            default_lifetime: self.default_lifetime,
            computing,
        })
    }
}

impl PruneableInterface for ProxyAdapter {
    /// `prune()` (`ProxyTrait`): the pool's, `false` when it cannot prune.
    fn prune(&self) -> bool {
        self.adapter
            .as_ref()
            .and_then(|adapter| adapter.prune_pool())
            .unwrap_or(false)
    }
}

impl ResettableInterface for ProxyAdapter {
    fn reset(&self) {
        self.reset_with(false);
    }

    /// `reset($shutdown)` (`ProxyTrait`): resets the pool when it can be.
    fn reset_with(&self, shutdown: bool) {
        if let Some(adapter) = &self.adapter {
            forward_reset(&**adapter, shutdown);
        }
    }
}
