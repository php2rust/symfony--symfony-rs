//! Port of Symfony\Component\Cache\Adapter\ChainAdapter.php: several pools
//! in order. An item is fetched from the first pool that has it, and
//! copied to the pools before that one; it is saved to and deleted from
//! every pool.
//!
//! The pools are [`AdapterInterface`] trait objects: wrap another PSR-6
//! pool in a [`ProxyAdapter`](crate::ProxyAdapter) first, as upstream's
//! constructor does (so a value that is no pool, upstream's
//! `InvalidArgumentException`, cannot be passed). There is no `ApcuAdapter`
//! to skip. `$syncItem` is [`sync_item`]; the recursive `$wrap` closure of
//! `get()` is [`ChainAdapter::wrap`], its `static` variables and the
//! `$metadata` reference are a [`GetCall`]. Items are values, so the item
//! `getItem()` returns is the one it synced, and the generator of
//! `getItems()` runs at once.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/ChainAdapter.php

use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable, Ttl};
use symfony_cache_contracts::{
    CacheInterface, Callback, METADATA_EXPIRY, METADATA_SAVE_FAILED, NamespacedPoolInterface,
};

use crate::adapter::forward_reset;
use crate::cache_item::{CacheItem, expiry_date, microtime};
use crate::contracts_trait::{self, CallbackWrapper, ChainAdapterCallback, Wrapping};
use crate::exception::{Exception, Kind};
use crate::{AdapterInterface, PruneableInterface, ResettableInterface};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$syncItem($sourceItem, $item, $defaultLifetime, $sourceMetadata)`:
/// `item` gets the value, hit flag and metadata of `source`, and the
/// expiry of the metadata (or the default lifetime).
fn sync_item(
    source: &mut CacheItem,
    mut item: CacheItem,
    default_lifetime: i64,
    source_metadata: Option<PhpArray>,
    computed_expiry: Option<f64>,
) -> CacheItem {
    source.is_taggable = false;
    let mut metadata = source_metadata.unwrap_or_else(|| source.metadata.get());
    metadata.remove(&Key::from(METADATA_SAVE_FAILED));

    item.value = source.value.clone();
    item.is_hit = source.is_hit;
    item.metadata = metadata.clone().into();
    item.new_metadata = metadata.clone();
    source.metadata.set(metadata.clone());

    match metadata.get(&Key::from(METADATA_EXPIRY)) {
        Some(expiry) if !expiry.is_null() => {
            let date = expiry_date(php2rs_compatibility_tools::value::ops::to_float(expiry));
            item.expires_at(date.as_ref());
        }
        _ if computed_expiry.is_some_and(|expiry| expiry != 0.0) => {
            item.expiry = computed_expiry;
        }
        _ if 0 < default_lifetime => {
            item.expires_after(Some(Ttl::Seconds(default_lifetime)));
            item.new_metadata.insert(
                METADATA_EXPIRY,
                item.expiry.map_or(Value::Null, Value::Float),
            );
        }
        _ => {}
    }
    item
}

/// `$setExpiryMetadata($item)`: keeps the expiry of an item to save, so
/// that it can be restored when the item is propagated to previous pools.
fn with_expiry_metadata(item: &CacheItem) -> CacheItem {
    let mut item = item.clone();
    match item.expiry {
        Some(expiry) if expiry != 0.0 => {
            item.new_metadata
                .insert(METADATA_EXPIRY, Value::Float(expiry));
        }
        _ => {
            item.new_metadata.remove(&Key::from(METADATA_EXPIRY));
        }
    }
    item
}

/// The state one `get()` call shares between its nested `$wrap` calls.
struct GetCall<'a, 'b> {
    key: &'a [u8],
    callback: RefCell<&'a mut Callback<'b, CacheItem>>,
    beta: Option<f64>,
    /// `$chainCallback`.
    chain_callback: ChainAdapterCallback,
    /// `$metadata`.
    metadata: RefCell<PhpArray>,
    /// `$lastItem`.
    last_item: RefCell<Option<CacheItem>>,
}

/// `class ChainAdapter`.
pub struct ChainAdapter {
    adapters: Vec<Arc<dyn AdapterInterface>>,
    default_lifetime: i64,
    /// `$this->computing` (`ContractsTrait`).
    computing: Mutex<HashSet<Vec<u8>>>,
    /// `$this->callbackWrapper` (`ContractsTrait`).
    callback_wrapper: Mutex<Option<CallbackWrapper>>,
}

impl fmt::Debug for ChainAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let adapters: Vec<String> = self.adapters.iter().map(|a| a.debug_type()).collect();
        f.debug_struct(Self::CLASS)
            .field("adapters", &adapters)
            .field("default_lifetime", &self.default_lifetime)
            .finish_non_exhaustive()
    }
}

impl ChainAdapter {
    /// `ChainAdapter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Adapter\\ChainAdapter";

    /// `new ChainAdapter($adapters, $defaultLifetime)`: the pools in the
    /// order items are fetched; `default_lifetime` is the lifetime of the
    /// items copied to the pools before the one that had them. Errs with
    /// an `InvalidArgumentException` without pools.
    pub fn new(
        adapters: Vec<Arc<dyn AdapterInterface>>,
        default_lifetime: i64,
    ) -> Result<Self, Throwable> {
        if adapters.is_empty() {
            return Err(Exception::invalid_argument(
                "At least one adapter must be specified.",
            ));
        }
        Ok(Self {
            adapters,
            default_lifetime,
            computing: Mutex::new(HashSet::new()),
            callback_wrapper: Mutex::new(None),
        })
    }

    /// `setCallbackWrapper($callbackWrapper)` (`ContractsTrait`): the
    /// wrapper of the callbacks `get()` calls on the last pool, `None` to
    /// call them directly; returns the previous one.
    pub fn set_callback_wrapper(
        &self,
        wrapper: Option<CallbackWrapper>,
    ) -> Option<CallbackWrapper> {
        std::mem::replace(&mut *lock(&self.callback_wrapper), wrapper)
    }

    /// `$wrap($item, $save)`: `get()` on the pool `i`, whose callback
    /// computes the value with the next pool; the last pool calls the
    /// caller's callback.
    fn wrap(
        &self,
        call: &GetCall<'_, '_>,
        i: usize,
        item: Option<&mut CacheItem>,
        save: &mut bool,
    ) -> Result<Value, Throwable> {
        let adapter = &self.adapters[i];
        let next = i + 1;
        let mut metadata = call.metadata.borrow().clone();
        let value = if next < self.adapters.len() {
            let beta = Some(if call.beta == Some(f64::INFINITY) {
                f64::INFINITY
            } else {
                0.0
            });
            let mut callback =
                |item: &mut CacheItem, save: &mut bool| self.wrap(call, next, Some(item), save);
            match adapter.as_cache() {
                Some(cache) => cache.get(call.key, &mut callback, beta, &mut metadata),
                None => self.do_get(call, adapter, &mut callback, beta, &mut metadata),
            }
        } else {
            let mut callback = |item: &mut CacheItem, save: &mut bool| {
                let value = (call.callback.borrow_mut())(item, save)?;
                call.chain_callback.set_save(*save);
                call.chain_callback.set_item(item);
                Ok(value)
            };
            self.do_get(call, adapter, &mut callback, call.beta, &mut metadata)
        };
        // `$metadata` is one variable for every pool of the chain: it keeps
        // the failed save of a next pool
        let mut shared = call.metadata.borrow_mut();
        if shared.contains_key(&Key::from(METADATA_SAVE_FAILED)) {
            metadata.insert(METADATA_SAVE_FAILED, Value::Bool(true));
        }
        *shared = metadata;
        drop(shared);
        let value = value?;
        if let Some(item) = item {
            let metadata = Some(call.metadata.borrow().clone());
            let computed_expiry = call.chain_callback.item().and_then(|item| item.expiry);
            let mut last = call.last_item.borrow_mut();
            let synced = if let Some(source) = last.as_mut() {
                sync_item(
                    source,
                    item.clone(),
                    self.default_lifetime,
                    metadata,
                    computed_expiry,
                )
            } else {
                // $lastItem is this item
                let mut source = item.clone();
                let mut synced = sync_item(
                    &mut source,
                    item.clone(),
                    self.default_lifetime,
                    metadata,
                    computed_expiry,
                );
                synced.is_taggable = false;
                *last = Some(synced.clone());
                synced
            };
            *item = synced;
        }
        *save = call.chain_callback.save();
        Ok(value)
    }

    /// `ContractsTrait::doGet($adapter, ...)` with the chain's state.
    fn do_get(
        &self,
        call: &GetCall<'_, '_>,
        adapter: &Arc<dyn AdapterInterface>,
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        let wrapper = lock(&self.callback_wrapper).clone();
        contracts_trait::do_get(
            &**adapter,
            Self::CLASS,
            &self.computing,
            None,
            call.key,
            callback,
            beta,
            metadata,
            wrapper.as_ref().map(|wrapper| Wrapping {
                wrapper,
                chain: Some(&call.chain_callback),
            }),
        )
    }

    /// `generateItems($items, $adapterIndex)`: the hits of a pool, then
    /// the misses fetched from the next pools and copied to this one.
    fn generate_items(
        &self,
        items: Vec<CacheItem>,
        adapter_index: usize,
    ) -> Result<Vec<CacheItem>, Throwable> {
        let next_index = adapter_index + 1;
        let next_adapter = self.adapters.get(next_index);
        let mut out = Vec::with_capacity(items.len());
        let mut misses = IndexMap::new();
        for item in items {
            if next_adapter.is_none() || item.is_hit() {
                out.push(item);
            } else {
                misses.insert(item.key.clone(), item);
            }
        }
        if let Some(next_adapter) = next_adapter
            && !misses.is_empty()
        {
            let adapter = &self.adapters[adapter_index];
            let missing: Vec<&[u8]> = misses.keys().map(Vec::as_slice).collect();
            let items = self.generate_items(next_adapter.get_items(&missing)?, next_index)?;
            for mut item in items {
                if item.is_hit()
                    && let Some(miss) = misses.get(&item.key)
                {
                    adapter.save(&sync_item(
                        &mut item,
                        miss.clone(),
                        self.default_lifetime,
                        None,
                        None,
                    ));
                }
                out.push(item);
            }
        }
        Ok(out)
    }

    /// `$this->adapters[$i]->$method()` from the last pool to the first,
    /// `true` when every call succeeded.
    fn all(
        &self,
        mut f: impl FnMut(&dyn AdapterInterface) -> Result<bool, Throwable>,
    ) -> Result<bool, Throwable> {
        let mut ok = true;
        for adapter in self.adapters.iter().rev() {
            ok = f(&**adapter)? && ok;
        }
        Ok(ok)
    }
}

impl CacheItemPoolInterface for ChainAdapter {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        let mut misses: Vec<CacheItem> = Vec::with_capacity(self.adapters.len());
        for (i, adapter) in self.adapters.iter().enumerate() {
            let mut item = adapter.get_item(key)?;
            if item.is_hit() {
                for (adapter, miss) in self.adapters[..i].iter().zip(&misses).rev() {
                    adapter.save(&sync_item(
                        &mut item,
                        miss.clone(),
                        self.default_lifetime,
                        None,
                        None,
                    ));
                }
                return Ok(item);
            }
            misses.push(item);
        }
        misses
            .pop()
            .ok_or_else(|| Exception::invalid_argument("At least one adapter must be specified."))
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        self.generate_items(self.adapters[0].get_items(keys)?, 0)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        for adapter in &self.adapters {
            if adapter.has_item(key)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn clear(&self) -> bool {
        self.clear_prefix(b"")
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.all(|adapter| adapter.delete_item(key))
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        self.all(|adapter| adapter.delete_items(keys))
    }

    fn save(&self, item: &CacheItem) -> bool {
        let item = with_expiry_metadata(item);
        self.all(|adapter| Ok(adapter.save(&item))).unwrap_or(false)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        let item = with_expiry_metadata(item);
        self.all(|adapter| Ok(adapter.save_deferred(&item)))
            .unwrap_or(false)
    }

    fn commit(&self) -> bool {
        self.all(|adapter| Ok(adapter.commit())).unwrap_or(false)
    }
}

impl AdapterInterface for ChainAdapter {
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        self.all(|adapter| Ok(adapter.clear_prefix(prefix)))
            .unwrap_or(false)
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

impl CacheInterface for ChainAdapter {
    type Item = CacheItem;

    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        // when other adapters follow, the first one is read with $beta = 0 below, so its hits need recomputing only once expired
        if beta != Some(f64::INFINITY) && 1 < self.adapters.len() {
            let item = self.adapters[0].get_item(key)?;
            if item.is_hit() {
                let item_metadata = item.metadata.get();
                let expiry = item_metadata
                    .get(&Key::from(METADATA_EXPIRY))
                    .filter(|expiry| !expiry.is_null())
                    .map_or(
                        f64::INFINITY,
                        php2rs_compatibility_tools::value::ops::to_float,
                    );
                if expiry > microtime() {
                    *metadata = item_metadata;
                    return Ok(item.get());
                }
            }
        }

        metadata.remove(&Key::from(METADATA_SAVE_FAILED));
        let call = GetCall {
            key,
            callback: RefCell::new(callback),
            beta,
            chain_callback: ChainAdapterCallback::new(),
            metadata: RefCell::new(std::mem::take(metadata)),
            last_item: RefCell::new(None),
        };
        let mut save = true;
        let value = self.wrap(&call, 0, None, &mut save);
        *metadata = call.metadata.into_inner();
        value
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_item(key)
    }
}

impl NamespacedPoolInterface for ChainAdapter {
    /// `withSubNamespace($namespace)`: a chain of the pools'
    /// sub-namespaces. Errs with a `BadMethodCallException` when a pool
    /// has no namespaces.
    fn with_sub_namespace(&self, namespace: &[u8]) -> Result<Self, Throwable> {
        let mut adapters = Vec::with_capacity(self.adapters.len());
        for adapter in &self.adapters {
            let Some(sub) = adapter.with_sub_namespace_pool(namespace) else {
                return Err(Exception::new(
                    Kind::BadMethodCall,
                    "All adapters must implement NamespacedPoolInterface to support namespaces.",
                )
                .thrown());
            };
            adapters.push(sub?);
        }
        Ok(Self {
            adapters,
            default_lifetime: self.default_lifetime,
            computing: Mutex::new(lock(&self.computing).clone()),
            callback_wrapper: Mutex::new(lock(&self.callback_wrapper).clone()),
        })
    }
}

impl PruneableInterface for ChainAdapter {
    /// `prune()`: prunes the pools that can be; `true` when each did.
    fn prune(&self) -> bool {
        let mut pruned = true;
        for adapter in &self.adapters {
            if let Some(result) = adapter.prune_pool() {
                pruned = result && pruned;
            }
        }
        pruned
    }
}

impl ResettableInterface for ChainAdapter {
    fn reset(&self) {
        self.reset_with(false);
    }

    fn reset_with(&self, shutdown: bool) {
        for adapter in &self.adapters {
            forward_reset(&**adapter, shutdown);
        }
    }
}

/// The classes and interfaces a `ChainAdapter` is an instance of.
const CHAIN_ADAPTER_TYPES: &[&str] = &[
    ChainAdapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Symfony\\Component\\Cache\\PruneableInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// A `ChainAdapter` as a PHP object (a container service); Rust code
/// reads its pool with
/// [`pool_of()`](crate::dependency_injection::pool_of).
#[derive(Debug, Clone)]
pub struct ChainAdapterObject(pub Arc<ChainAdapter>);

impl php2rs_compatibility_tools::value::PhpObject for ChainAdapterObject {
    fn class(&self) -> &str {
        ChainAdapter::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        CHAIN_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = crate::adapter::pool_methods();
        methods.push("setCallbackWrapper".to_owned());
        methods
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        if name.eq_ignore_ascii_case("setCallbackWrapper") {
            return Some(contracts_trait::call_set_callback_wrapper(
                ChainAdapter::CLASS,
                arguments,
                |wrapper| self.0.set_callback_wrapper(wrapper),
            ));
        }
        crate::adapter::call_pool_method(&*self.0, name, arguments)
    }
}
