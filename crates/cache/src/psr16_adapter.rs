//! Port of Symfony\Component\Cache\Adapter\Psr16Adapter.php: an
//! [`AbstractAdapter`] over a PSR-16 cache (psr/simple-cache's
//! `CacheInterface`), with `_` between the namespace and the keys.
//!
//! The cache gets the values as the pools store them (a `ValueWrapper`
//! object when an item has metadata). Upstream's `ProxyTrait::prune()` and
//! `reset()` reach the cache only when it is pruneable or resettable,
//! which a `dyn CacheInterface` does not say: this adapter does neither
//! (upstream's tests skip `testPrune`: "Psr16adapter just proxies").
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/Psr16Adapter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::object::StdClass;
use psr_cache::Throwable;
use psr_simple_cache::{CacheInterface, Ttl};

use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::value_wrapper::Packed;
use crate::{ResettableInterface, marshaller};

/// `Psr16Adapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\Psr16Adapter";

/// `Symfony\Component\Cache\Adapter\Psr16Adapter`.
pub type Psr16Adapter = AbstractAdapter<Psr16>;

/// The PSR-16 cache behind a [`Psr16Adapter`].
#[derive(Clone)]
pub struct Psr16 {
    pool: Arc<dyn CacheInterface>,
    /// The cache when it implements `ResetInterface`.
    resettable: Option<Arc<dyn ResettableInterface + Send + Sync>>,
    /// `miss`: the default `getMultiple()` gives for a miss, told apart
    /// from every stored value by identity.
    miss: Value,
}

impl std::fmt::Debug for Psr16 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Psr16").finish_non_exhaustive()
    }
}

impl AbstractAdapter<Psr16> {
    /// `new Psr16Adapter($pool, $namespace, $defaultLifetime)` over a cache
    /// that is not a `ResetInterface`: `reset()` of the pool does nothing.
    pub fn create(
        pool: Arc<dyn CacheInterface>,
        namespace: &[u8],
        default_lifetime: i64,
    ) -> Result<Self, Throwable> {
        Self::with(pool, None, namespace, default_lifetime)
    }

    /// `new Psr16Adapter($pool, $namespace, $defaultLifetime)` over a cache
    /// that is a `ResetInterface`, such as [`Psr16Cache`](crate::Psr16Cache):
    /// `reset()` of the pool resets the cache.
    pub fn create_resettable<P>(
        pool: Arc<P>,
        namespace: &[u8],
        default_lifetime: i64,
    ) -> Result<Self, Throwable>
    where
        P: CacheInterface + ResettableInterface + Send + Sync + 'static,
    {
        let resettable: Arc<dyn ResettableInterface + Send + Sync> = Arc::clone(&pool) as _;
        Self::with(pool, Some(resettable), namespace, default_lifetime)
    }

    fn with(
        pool: Arc<dyn CacheInterface>,
        resettable: Option<Arc<dyn ResettableInterface + Send + Sync>>,
        namespace: &[u8],
        default_lifetime: i64,
    ) -> Result<Self, Throwable> {
        let backend = Psr16 {
            pool,
            resettable,
            miss: StdClass::object(php2rs_compatibility_tools::value::PhpArray::new()),
        };
        Self::new(backend, namespace, default_lifetime)
    }
}

impl Backend for Psr16 {
    const CLASS: &'static str = CLASS;
    const NS_SEPARATOR: u8 = b'_';

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        let keys: Vec<&[u8]> = ids.iter().map(Vec::as_slice).collect();
        let mut values = Vec::new();
        for (key, value) in self.pool.get_multiple(&keys, self.miss.clone())? {
            if value.identical(&self.miss) {
                continue;
            }
            if let Some(packed) = marshaller::unpack(value) {
                values.push((key, packed));
            }
        }
        Ok(values)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        self.pool.has(id)
    }

    fn do_clear(&self, _namespace: &[u8]) -> Result<bool, Throwable> {
        Ok(self.pool.clear())
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        let keys: Vec<&[u8]> = ids.iter().map(Vec::as_slice).collect();
        self.pool.delete_multiple(&keys)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(&[u8], Value)> = values
            .iter()
            .map(|(id, packed)| (id.as_slice(), marshaller::pack(packed)))
            .collect();
        let ttl = (lifetime != 0).then_some(Ttl::Seconds(lifetime));
        self.pool.set_multiple(&values, ttl)
    }

    /// `getId($key)`: a key that starts like a sub-namespace gets one more
    /// dot.
    fn encode_key(&self, key: &[u8]) -> Result<Option<Vec<u8>>, Throwable> {
        Ok(crate::proxy_adapter::looks_like_sub_namespace(key).then(|| [b".", key].concat()))
    }

    /// `withSubNamespace($namespace)`: keys can contain the separator, so
    /// sub-namespaces are prefixed with a dot and their length.
    fn encode_sub_namespace(&self, namespace: &[u8]) -> Option<Vec<u8>> {
        Some([format!(".{}.", namespace.len()).as_bytes(), namespace].concat())
    }

    /// `reset($shutdown)` (`ProxyTrait`), which replaces the one of
    /// `AbstractAdapter`: resets the cache when it can be.
    fn reset_instead(&self, shutdown: bool) -> bool {
        if let Some(cache) = &self.resettable {
            if cache.is_shutdown_aware() {
                cache.reset_with(shutdown);
            } else {
                cache.reset();
            }
        }
        true
    }

    fn duplicate(&self) -> Self {
        self.clone()
    }
}
