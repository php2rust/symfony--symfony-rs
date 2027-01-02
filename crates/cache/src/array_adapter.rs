//! `ArrayAdapter`: a pool in memory, for one process. By default it keeps a
//! deep copy of each value (var-exporter's `DeepCloner`, php-value's
//! `deep_clone`), so later changes to a saved object do not reach the
//! cache; a value that cannot be copied is not saved and a warning is
//! logged. It can bound the lifetime of items and their number (least
//! recently used first), and read the time from a clock.
//!
//! An `ArrayAdapter` is a handle, as a PHP object is: cloning it gives the
//! same pool, and `withSubNamespace()` returns the same sub-pool each time.
//! Keys are validated on every call (PHP validates them in `assert()`,
//! which the tests enable).
//!
//! Upstream: symfony/cache Adapter/ArrayAdapter.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::deep_clone::{deep_clone, is_static};
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use psr_log::LoggerInterface;
use symfony_cache_contracts::{
    CacheInterface, Callback, METADATA_EXPIRY, METADATA_SAVE_FAILED, METADATA_TAGS,
    NamespacedPoolInterface,
};

use crate::ResettableInterface;
use crate::adapter::AdapterInterface;
use crate::cache_item::{CacheItem, SharedPsrClock, now};
use crate::exception::Exception;

/// A stored value, as `$this->values` holds it.
#[derive(Debug, Clone)]
pub enum StoredValue {
    /// A miss that was looked up (`null`), tracked when there is no
    /// `maxItems`.
    Miss,
    /// A value kept as it is: any value without deep copies, or a static
    /// value other than `null` and strings holding `:`.
    Plain(Value),
    /// A `DeepCloner`: the copy that is copied again on each read.
    Cloner(Value),
}

/// When a stored item expires: `PHP_INT_MAX` (never) or a Unix time.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Expiry {
    Never,
    At(f64),
}

impl Expiry {
    fn after(self, now: f64) -> bool {
        match self {
            Self::Never => true,
            Self::At(t) => t > now,
        }
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP_INT_MAX compared as a float"
    )]
    const fn as_f64(self) -> f64 {
        match self {
            Self::Never => i64::MAX as f64,
            Self::At(t) => t,
        }
    }
}

#[derive(Debug)]
struct State {
    values: IndexMap<Vec<u8>, StoredValue>,
    tags: HashMap<Vec<u8>, PhpArray>,
    expiries: HashMap<Vec<u8>, Expiry>,
    /// The first time an item can expire, with `maxItems`.
    next_expiry: f64,
    explicit_expiries: HashMap<Vec<u8>, f64>,
    sub_pools: IndexMap<Vec<u8>, ArrayAdapter>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            values: IndexMap::new(),
            tags: HashMap::new(),
            expiries: HashMap::new(),
            next_expiry: f64::INFINITY,
            explicit_expiries: HashMap::new(),
            sub_pools: IndexMap::new(),
        }
    }
}

impl State {
    fn delete(&mut self, key: &[u8]) {
        self.values.shift_remove(key);
        self.tags.remove(key);
        self.expiries.remove(key);
        self.explicit_expiries.remove(key);
    }

    /// Moves the item last in the storage (`maxItems`' LRU order).
    fn touch(&mut self, key: &[u8]) {
        if let Some(value) = self.values.shift_remove(key) {
            self.values.insert(key.to_vec(), value);
        }
    }

    /// Makes room for one item among `max_items`: expired items leave
    /// first, then the least recently used one.
    fn evict(&mut self, now: f64, max_items: usize) {
        // Vacuum expired items while they come first in access order
        while let Some((key, _)) = self.values.first()
            && self.expiries.get(key).is_none_or(|e| !e.after(now))
        {
            let key = key.clone();
            self.delete(&key);
        }
        // Access order and expiry order can differ. Only scan a full pool when an item could have expired.
        if self.next_expiry <= now && self.values.len() >= max_items {
            let expired: Vec<Vec<u8>> = self
                .expiries
                .iter()
                .filter(|(_, e)| !e.after(now))
                .map(|(key, _)| key.clone())
                .collect();
            for key in expired {
                self.delete(&key);
            }
            self.next_expiry = self
                .expiries
                .values()
                .map(|e| e.as_f64())
                .fold(f64::INFINITY, f64::min);
        }
        if self.values.len() >= max_items
            && let Some((key, _)) = self.values.first()
        {
            let key = key.clone();
            self.delete(&key);
        }
    }
}

struct Inner {
    default_lifetime: i64,
    deep_clone: bool,
    max_lifetime: f64,
    max_items: usize,
    clock: Option<SharedPsrClock>,
    logger: Mutex<Option<Arc<dyn LoggerInterface>>>,
    state: Mutex<State>,
}

/// `Symfony\Component\Cache\Adapter\ArrayAdapter`.
#[derive(Clone)]
pub struct ArrayAdapter(Arc<Inner>);

impl fmt::Debug for ArrayAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ArrayAdapter")
            .field("default_lifetime", &self.0.default_lifetime)
            .field("deep_clone", &self.0.deep_clone)
            .field("max_lifetime", &self.0.max_lifetime)
            .field("max_items", &self.0.max_items)
            .finish_non_exhaustive()
    }
}

/// Locks a pool map. The maps are replaced entry by entry, so a panic
/// leaves no half-written entry: a poisoned lock is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ArrayAdapter {
    /// `ArrayAdapter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";

    /// `new ArrayAdapter()`: no default lifetime, deep copies, no bounds,
    /// the system clock.
    pub fn new() -> Self {
        Self::build(0, true, 0.0, 0, None)
    }

    fn build(
        default_lifetime: i64,
        deep_clone: bool,
        max_lifetime: f64,
        max_items: usize,
        clock: Option<SharedPsrClock>,
    ) -> Self {
        Self(Arc::new(Inner {
            default_lifetime,
            deep_clone,
            max_lifetime,
            max_items,
            clock,
            logger: Mutex::new(None),
            state: Mutex::new(State::default()),
        }))
    }

    /// `new ArrayAdapter($defaultLifetime, $deepClone, $maxLifetime,
    /// $maxItems, $clock)`. Errs with an `InvalidArgumentException` for a
    /// negative `max_lifetime` or `max_items`.
    pub fn with_options(
        default_lifetime: i64,
        deep_clone: bool,
        max_lifetime: f64,
        max_items: i64,
        clock: Option<SharedPsrClock>,
    ) -> Result<Self, Throwable> {
        if 0.0 > max_lifetime {
            return Err(Exception::invalid_argument(format!(
                "Argument $maxLifetime must be positive, {max_lifetime:.6} passed."
            )));
        }
        let Ok(max_items) = usize::try_from(max_items) else {
            return Err(Exception::invalid_argument(format!(
                "Argument $maxItems must be a positive integer, {max_items} passed."
            )));
        };
        Ok(Self::build(
            default_lifetime,
            deep_clone,
            max_lifetime,
            max_items,
            clock,
        ))
    }

    /// `setLogger($logger)` (`LoggerAwareTrait`).
    pub fn set_logger(&self, logger: Arc<dyn LoggerInterface>) {
        *lock(&self.0.logger) = Some(logger);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.0.state)
    }

    fn current_time(&self) -> f64 {
        now(self.0.clock.as_deref())
    }

    fn log(&self, message: &str, key: &[u8]) {
        let logger = lock(&self.0.logger).clone();
        CacheItem::log(
            logger.as_deref(),
            message,
            vec![
                ("key", Value::String(PhpString::from(key.to_vec()))),
                ("cache-adapter", Value::from(Self::CLASS)),
            ],
        );
    }

    /// The `$createCacheItem` closure.
    fn create_cache_item(
        &self,
        key: &[u8],
        value: Value,
        is_hit: bool,
        state: &State,
    ) -> CacheItem {
        let mut metadata = PhpArray::new();
        if let Some(tags) = state.tags.get(key) {
            metadata.insert(METADATA_TAGS, Value::Array(tags.clone()));
        }
        if let Some(expiry) = state.explicit_expiries.get(key) {
            metadata.insert(METADATA_EXPIRY, Value::Float(*expiry));
        }
        CacheItem {
            key: key.to_vec(),
            value,
            is_hit,
            metadata: metadata.into(),
            clock: self.0.clock.clone(),
            ..CacheItem::default()
        }
    }

    /// `unfreeze($key, &$isHit)`: the value of a hit, copied again from a
    /// `DeepCloner`. A copy that fails is logged and makes the item a miss.
    fn unfreeze(&self, key: &[u8], is_hit: &mut bool, state: &mut State) -> Value {
        match state.values.get(key) {
            Some(StoredValue::Cloner(value)) => match deep_clone(value) {
                Ok(copy) => copy,
                Err(e) => {
                    self.log(&format!("Failed to clone key \"{{key}}\": {e}"), key);
                    *is_hit = false;
                    if self.0.max_items == 0 {
                        state.values.insert(key.to_vec(), StoredValue::Miss);
                        state.tags.remove(key);
                        state.expiries.remove(key);
                        state.explicit_expiries.remove(key);
                    }
                    Value::Null
                }
            },
            Some(StoredValue::Plain(value)) => value.clone(),
            Some(StoredValue::Miss) | None => Value::Null,
        }
    }

    /// The value of a hit and whether it still is one.
    fn read(&self, key: &[u8], state: &mut State) -> (Value, bool) {
        let mut is_hit = true;
        let value = if self.0.deep_clone {
            self.unfreeze(key, &mut is_hit, state)
        } else {
            match state.values.get(key) {
                Some(StoredValue::Plain(v) | StoredValue::Cloner(v)) => v.clone(),
                _ => Value::Null,
            }
        };
        (value, is_hit)
    }

    /// `hasItem()` on a locked state.
    fn has(&self, key: &[u8], state: &mut State) -> Result<bool, Throwable> {
        if state
            .expiries
            .get(key)
            .is_some_and(|e| e.after(self.current_time()))
        {
            if self.0.max_items > 0 {
                state.touch(key);
            }
            return Ok(true);
        }
        CacheItem::validate_key_bytes(key)?;
        if state.expiries.contains_key(key) {
            state.delete(key);
        }
        Ok(false)
    }

    /// `getValues($raw)`: the stored values, `null` for a tracked miss. With
    /// deep copies and not `raw`, each value is `serialize()`d (a value whose
    /// copy fails is left out); otherwise they are given as stored.
    pub fn get_values(&self, raw: bool) -> Vec<(Vec<u8>, StoredValue)> {
        let values: Vec<(Vec<u8>, StoredValue)> = self
            .state()
            .values
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !self.0.deep_clone || raw {
            return values;
        }
        values
            .into_iter()
            .filter_map(|(k, v)| {
                let value = match v {
                    StoredValue::Miss => return Some((k, StoredValue::Miss)),
                    StoredValue::Plain(v) => v,
                    StoredValue::Cloner(v) => deep_clone(&v).ok()?,
                };
                Some((k, StoredValue::Plain(Value::String(serialize(&value)))))
            })
            .collect()
    }

    /// `clone $this` then `clear()`: a new empty pool with this one's
    /// options.
    fn fresh(&self) -> Self {
        let pool = Self::build(
            self.0.default_lifetime,
            self.0.deep_clone,
            self.0.max_lifetime,
            self.0.max_items,
            self.0.clock.clone(),
        );
        lock(&pool.0.logger).clone_from(&lock(&self.0.logger));
        pool
    }
}

impl Default for ArrayAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl CacheItemPoolInterface for ArrayAdapter {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        let mut state = self.state();
        let mut is_hit = self.has(key, &mut state)?;
        let value = if is_hit {
            let (value, hit) = self.read(key, &mut state);
            is_hit = hit;
            value
        } else {
            if self.0.max_items == 0 {
                state.values.insert(key.to_vec(), StoredValue::Miss);
            }
            Value::Null
        };
        Ok(self.create_cache_item(key, value, is_hit, &state))
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        let mut state = self.state();
        for key in keys {
            if !state.expiries.contains_key(*key) {
                CacheItem::validate_key_bytes(key)?;
            }
        }
        let now = self.current_time();
        let mut items = Vec::with_capacity(keys.len());
        for key in keys {
            let mut is_hit = match state.expiries.get(*key) {
                Some(e) if e.after(now) => true,
                Some(_) => {
                    state.delete(key);
                    false
                }
                None => false,
            };
            let value = if is_hit {
                if self.0.max_items > 0 {
                    state.touch(key);
                }
                let (value, hit) = self.read(key, &mut state);
                is_hit = hit;
                value
            } else {
                if self.0.max_items == 0 {
                    state.values.insert(key.to_vec(), StoredValue::Miss);
                }
                Value::Null
            };
            items.push(self.create_cache_item(key, value, is_hit, &state));
        }
        Ok(items)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.has(key, &mut self.state())
    }

    fn clear(&self) -> bool {
        self.clear_prefix(b"")
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        CacheItem::validate_key_bytes(key)?;
        self.state().delete(key);
        Ok(true)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        for key in keys {
            CacheItem::validate_key_bytes(key)?;
        }
        let mut state = self.state();
        for key in keys {
            state.delete(key);
        }
        Ok(true)
    }

    fn save(&self, item: &CacheItem) -> bool {
        let key = item.key.as_slice();
        let now = self.current_time();
        let mut expiry = match item.expiry {
            Some(0.0) => Some(Expiry::Never),
            Some(e) if e <= now => {
                self.state().delete(key);
                return true;
            }
            Some(e) => Some(Expiry::At(e)),
            None => None,
        };
        let value = if self.0.deep_clone {
            match deep_clone(&item.value) {
                Err(e) => {
                    let mut state = self.state();
                    if !state.expiries.contains_key(key) {
                        state.values.shift_remove(key);
                    }
                    drop(state);
                    let message = format!(
                        "Failed to save key \"{{key}}\" of type {}: {e}",
                        item.value.debug_type()
                    );
                    self.log(&message, key);
                    return false;
                }
                Ok(copy) => {
                    let wrap = !is_static(&item.value)
                        || matches!(item.value, Value::Null)
                        || matches!(&item.value, Value::String(s) if s.as_bytes().contains(&b':'));
                    if wrap {
                        StoredValue::Cloner(copy)
                    } else {
                        StoredValue::Plain(item.value.clone())
                    }
                }
            }
        } else {
            StoredValue::Plain(item.value.clone())
        };
        let max_lifetime = self.0.max_lifetime;
        if expiry.is_none() && 0 < self.0.default_lifetime {
            #[expect(
                clippy::cast_precision_loss,
                reason = "PHP adds an int lifetime to a float time"
            )]
            let lifetime = self.0.default_lifetime as f64;
            let bound = if max_lifetime == 0.0 {
                lifetime
            } else {
                max_lifetime
            };
            expiry = Some(Expiry::At(
                now + if lifetime > bound {
                    max_lifetime
                } else {
                    lifetime
                },
            ));
        } else if max_lifetime != 0.0 && expiry.is_none_or(|e| e.as_f64() > now + max_lifetime) {
            expiry = Some(Expiry::At(now + max_lifetime));
        }
        let mut state = self.state();
        if self.0.max_items > 0 {
            state.values.shift_remove(key);
            state.tags.remove(key);
            state.evict(now, self.0.max_items);
            state.next_expiry = state
                .next_expiry
                .min(expiry.map_or(f64::INFINITY, Expiry::as_f64));
        }
        let stored = expiry.unwrap_or(Expiry::Never);
        state.values.insert(key.to_vec(), value);
        state.expiries.insert(key.to_vec(), stored);
        match stored {
            Expiry::At(t) if item.expiry.is_some() => {
                state.explicit_expiries.insert(key.to_vec(), t);
            }
            _ => {
                state.explicit_expiries.remove(key);
            }
        }
        match item.new_metadata.get(&Key::from(METADATA_TAGS)) {
            Some(Value::Array(tags)) => {
                state.tags.insert(key.to_vec(), tags.clone());
            }
            _ => {
                state.tags.remove(key);
            }
        }
        true
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.save(item)
    }

    fn commit(&self) -> bool {
        true
    }
}

impl AdapterInterface for ArrayAdapter {
    fn as_cache(
        &self,
    ) -> Option<&dyn symfony_cache_contracts::CacheInterface<Item = crate::CacheItem>> {
        Some(self)
    }

    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        if !prefix.is_empty() {
            let now = self.current_time();
            let mut state = self.state();
            let keys: Vec<Vec<u8>> = state.values.keys().cloned().collect();
            for key in keys {
                let expired = state.expiries.get(&key).is_none_or(|e| !e.after(now));
                if expired || key.starts_with(prefix) {
                    state.delete(&key);
                }
            }
            return true;
        }
        let mut state = self.state();
        let mut sub_pools = std::mem::take(&mut state.sub_pools);
        // Keep a cleared namespace only while a caller still holds it or
        // one of its children.
        sub_pools.retain(|_, pool| {
            pool.clear();
            !pool.state().sub_pools.is_empty() || Arc::strong_count(&pool.0) > 1
        });
        *state = State {
            sub_pools,
            ..State::default()
        };
        true
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn reset_pool(&self) {
        ResettableInterface::reset(self);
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
}

impl CacheInterface for ArrayAdapter {
    type Item = CacheItem;

    /// `get()`: works in memory, so there is no stampede protection; a
    /// miss or `beta = INF` computes the value.
    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        let mut item = self.get_item(key)?;
        *metadata = symfony_cache_contracts::ItemInterface::get_metadata(&item);
        if beta == Some(f64::INFINITY) || !item.is_hit() {
            let mut save = true;
            let value = callback(&mut item, &mut save)?;
            item.set(value);
            if save && !self.save(&item) {
                metadata.insert(METADATA_SAVE_FAILED, Value::Bool(true));
            }
        }
        Ok(item.get())
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_item(key)
    }
}

impl NamespacedPoolInterface for ArrayAdapter {
    fn with_sub_namespace(&self, namespace: &[u8]) -> Result<Self, Throwable> {
        CacheItem::validate_key_bytes(namespace)?;
        let mut state = self.state();
        if let Some(pool) = state.sub_pools.get(namespace) {
            return Ok(pool.clone());
        }
        let pool = self.fresh();
        state.sub_pools.insert(namespace.to_vec(), pool.clone());
        Ok(pool)
    }
}

impl ResettableInterface for ArrayAdapter {
    fn reset(&self) {
        self.clear();
    }
}

/// The classes and interfaces an `ArrayAdapter` is an instance of.
const ARRAY_ADAPTER_TYPES: &[&str] = &[
    ArrayAdapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// An `ArrayAdapter` as a PHP object (a container service). Rust code
/// gets the pool with [`ArrayAdapterObject::adapter`].
#[derive(Debug, Clone)]
pub struct ArrayAdapterObject(pub ArrayAdapter);

impl ArrayAdapterObject {
    /// The pool of a value that holds an `ArrayAdapterObject`.
    #[must_use]
    pub fn adapter(value: &Value) -> Option<ArrayAdapter> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(object.0.clone())
    }
}

impl php2rs_compatibility_tools::value::PhpObject for ArrayAdapterObject {
    fn class(&self) -> &str {
        ArrayAdapter::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        ARRAY_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "clear",
            "commit",
            "deleteItem",
            "deleteItems",
            "hasItem",
            "reset",
            "setLogger",
        ]
        .iter()
        .chain(&crate::object_methods::CONTRACT_METHODS)
        .map(|&method| method.to_owned())
        .collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        let bytes = |value: &Value| {
            value
                .to_php_string()
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
        };
        let string = || arguments.first().map_or_else(Vec::new, bytes);
        let thrown = |e: Throwable| crate::abstract_adapter::to_thrown(&e);
        Some(match name.to_ascii_lowercase().as_str() {
            "clear" => Ok(Value::Bool(self.0.clear_prefix(&string()))),
            "commit" => Ok(Value::Bool(self.0.commit())),
            "deleteitem" => self
                .0
                .delete_item(&string())
                .map(Value::Bool)
                .map_err(thrown),
            "deleteitems" => {
                let keys: Vec<Vec<u8>> = arguments
                    .first()
                    .and_then(Value::as_array)
                    .map_or_else(Vec::new, |keys| keys.values().map(bytes).collect());
                let keys: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
                self.0.delete_items(&keys).map(Value::Bool).map_err(thrown)
            }
            "hasitem" => self.0.has_item(&string()).map(Value::Bool).map_err(thrown),
            "reset" => {
                ResettableInterface::reset(&self.0);
                Ok(Value::Null)
            }
            "setlogger" => {
                if let Some(Value::Object(logger)) = arguments.first() {
                    self.0
                        .set_logger(Arc::new(crate::abstract_adapter::ObjectLogger(
                            logger.clone(),
                        )));
                }
                Ok(Value::Null)
            }
            _ => return crate::object_methods::call_contract_method(&self.0, name, arguments),
        })
    }
}
