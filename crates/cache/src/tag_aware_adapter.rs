//! Port of Symfony\Component\Cache\Adapter\TagAwareAdapter.php: a pool
//! that stores each item's tags, with their versions, in the item's
//! metadata, and the versions under `"$tag\1tags\1"` in a tags pool
//! (the items pool unless another is given). Invalidating a tag deletes
//! its version, so the items saved with the old one become misses.
//!
//! The pools are trait objects: `instanceof PruneableInterface`,
//! `ResettableInterface` and `NamespacedPoolInterface` are the
//! [`AdapterInterface`] methods `prune_pool()`, `reset_pool()` and
//! `with_sub_namespace_pool()`. The bound closures are methods. Items are
//! values: the items `commit()` saves are copies of the deferred ones, so
//! only their metadata (shared by every copy of a [`CacheItem`]) reaches
//! the caller's item, as it does in PHP. Keys are bytes, so there is no
//! `yieldRequestedKeys()` for numeric string keys: the items keep their
//! keys. `__serialize()`/`__unserialize()` (which refuse) have nothing to
//! refuse here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/TagAwareAdapter.php

use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use psr_log::LoggerInterface;
use symfony_cache_contracts::{
    CacheInterface, Callback, METADATA_TAGS, NAMESPACED_POOL_INTERFACE, NamespacedPoolInterface,
    TagAwareCacheInterface,
};

use crate::adapter::forward_reset;
use crate::cache_item::{CacheItem, microtime};
use crate::contracts_trait::{self, CallbackWrapper, Wrapping};
use crate::exception::{Exception, Kind};
use crate::{AdapterInterface, PruneableInterface, ResettableInterface, TagAwareAdapterInterface};

/// `TagAwareAdapter::TAGS_PREFIX`.
pub const TAGS_PREFIX: &[u8] = b"\x01tags\x01";

/// The prefix of the tags of an item saved before Symfony 6.1.
const LEGACY_TAGS_PREFIX: &[u8] = b"\0tags\0";

/// A tag and its version, in the order PHP's arrays keep them.
type Versions = IndexMap<Vec<u8>, Value>;

/// `$this->knownTagVersions`: per tag, until when its version is trusted,
/// and the version.
type KnownVersions = IndexMap<Vec<u8>, (f64, Value)>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

fn concat(a: &[u8], b: &[u8]) -> Vec<u8> {
    [a, b].concat()
}

/// A metadata tag list (`$tag => $version`) as [`Versions`]; anything
/// else is no tags.
/// `validateItemKey($key)`: errs for a key that is the key of a tag's
/// version.
fn validate_item_key(key: &[u8]) -> Result<(), Throwable> {
    if key.ends_with(TAGS_PREFIX) || key.starts_with(LEGACY_TAGS_PREFIX) {
        return Err(Exception::invalid_argument(format!(
            "Cache key \"{}\" is reserved to store tags.",
            String::from_utf8_lossy(key)
        )));
    }
    Ok(())
}

fn versions_of(value: &Value) -> Versions {
    match value {
        Value::Array(tags) => tags
            .iter()
            .map(|(k, v)| (key_bytes(k), v.clone()))
            .collect(),
        _ => Versions::new(),
    }
}

fn to_array(versions: &Versions) -> PhpArray {
    versions
        .iter()
        .map(|(tag, version)| (Key::from_bytes(tag), version.clone()))
        .collect()
}

/// `random_bytes(6)`.
fn random_bytes() -> Result<Value, Throwable> {
    let mut bytes = [0u8; 6];
    getrandom::fill(&mut bytes)
        .map_err(|e| Throwable::from(Box::new(e) as Box<dyn std::error::Error + Send + Sync>))?;
    Ok(Value::String(PhpString::from(bytes.to_vec())))
}

/// `class TagAwareAdapter`.
pub struct TagAwareAdapter {
    pool: Arc<dyn AdapterInterface>,
    tags: Arc<dyn AdapterInterface>,
    known_tag_versions_ttl: f64,
    deferred: Mutex<IndexMap<Vec<u8>, CacheItem>>,
    /// Shared by the clones `withSubNamespace()` makes.
    known_tag_versions: Arc<Mutex<KnownVersions>>,
    logger: Mutex<Option<Arc<dyn LoggerInterface>>>,
    /// `$this->computing` (`ContractsTrait`).
    computing: Mutex<HashSet<Vec<u8>>>,
    /// `$this->callbackWrapper` (`ContractsTrait`).
    callback_wrapper: Mutex<Option<CallbackWrapper>>,
}

impl fmt::Debug for TagAwareAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(Self::CLASS)
            .field("pool", &self.pool.debug_type())
            .field("tags", &self.tags.debug_type())
            .finish_non_exhaustive()
    }
}

impl TagAwareAdapter {
    /// `TagAwareAdapter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";

    /// `new TagAwareAdapter($itemsPool, $tagsPool, $knownTagVersionsTtl)`:
    /// the tags pool defaults to the items pool, the TTL to `0.15`.
    pub fn new(
        items_pool: Arc<dyn AdapterInterface>,
        tags_pool: Option<Arc<dyn AdapterInterface>>,
        known_tag_versions_ttl: Option<f64>,
    ) -> Self {
        let tags = tags_pool.unwrap_or_else(|| Arc::clone(&items_pool));
        Self {
            pool: items_pool,
            tags,
            known_tag_versions_ttl: known_tag_versions_ttl.unwrap_or(0.15),
            deferred: Mutex::new(IndexMap::new()),
            known_tag_versions: Arc::new(Mutex::new(KnownVersions::new())),
            logger: Mutex::new(None),
            computing: Mutex::new(HashSet::new()),
            callback_wrapper: Mutex::new(None),
        }
    }

    /// `setCallbackWrapper($callbackWrapper)` (`ContractsTrait`): the
    /// wrapper of the callbacks `get()` calls, `None` to call them
    /// directly; returns the previous one.
    pub fn set_callback_wrapper(
        &self,
        wrapper: Option<CallbackWrapper>,
    ) -> Option<CallbackWrapper> {
        std::mem::replace(&mut *lock(&self.callback_wrapper), wrapper)
    }

    /// `setLogger($logger)` (`LoggerAwareTrait`).
    pub fn set_logger(&self, logger: Arc<dyn LoggerInterface>) {
        *lock(&self.logger) = Some(logger);
    }

    /// The keys of `$this->deferred`, for the tests that read it with
    /// reflection.
    pub fn deferred_keys(&self) -> Vec<Vec<u8>> {
        lock(&self.deferred).keys().cloned().collect()
    }

    /// The tags of `$this->knownTagVersions`, for the tests that read it
    /// with reflection.
    pub fn known_tags(&self) -> Vec<Vec<u8>> {
        lock(&self.known_tag_versions).keys().cloned().collect()
    }

    /// Sets a known version of a tag, for the tests that write
    /// `$this->knownTagVersions` with reflection.
    pub fn set_known_tag_version(&self, tag: &[u8], expiration: f64, version: Value) {
        lock(&self.known_tag_versions).insert(tag.to_vec(), (expiration, version));
    }

    /// `getTagVersions($tagsByKey, $persistTags)`: the version of each tag
    /// the items have, fetched from the tags pool unless every known
    /// version is still trusted and matches; with `persist_tags`, a tag
    /// without a version gets a new one.
    fn get_tag_versions(
        &self,
        tags_by_key: &IndexMap<Vec<u8>, Versions>,
        persist_tags: bool,
    ) -> Result<Versions, Throwable> {
        let mut tag_versions = Versions::new();
        let mut fetch_tag_versions = persist_tags;

        for tags in tags_by_key.values() {
            for (tag, version) in tags {
                tag_versions
                    .entry(tag.clone())
                    .or_insert_with(|| version.clone());
            }
            if fetch_tag_versions {
                continue;
            }
            for (tag, version) in tags {
                if !tag_versions[tag].identical(version) {
                    fetch_tag_versions = true;
                }
            }
        }

        if tag_versions.is_empty() {
            return Ok(Versions::new());
        }

        let now = microtime();
        let mut tags: IndexMap<Vec<u8>, Vec<u8>> = IndexMap::new();
        {
            let known = lock(&self.known_tag_versions);
            for (tag, version) in &tag_versions {
                tags.insert(concat(tag, TAGS_PREFIX), tag.clone());
                let (expiration, known_version) =
                    known.get(tag).map_or((0.0, &Value::Null), |(e, v)| (*e, v));
                if fetch_tag_versions || now > expiration || !known_version.identical(version) {
                    // reuse previously fetched tag versions until the expiration
                    fetch_tag_versions = true;
                }
            }
        }

        if !fetch_tag_versions {
            return Ok(tag_versions);
        }

        let mut new_tags: IndexMap<Vec<u8>, CacheItem> = IndexMap::new();
        let mut new_version: Option<Value> = None;
        let expiration = now + self.known_tag_versions_ttl;
        let ids: Vec<&[u8]> = tags.keys().map(Vec::as_slice).collect();
        let fetched = self.tags.get_items(&ids)?;
        {
            let mut known = lock(&self.known_tag_versions);
            for mut version in fetched {
                let Some(tag) = tags.get(version.get_key()).cloned() else {
                    continue;
                };
                known.shift_remove(&tag); // update FIFO
                let value = version.get();
                if !matches!(value, Value::Null) {
                    known.insert(tag.clone(), (expiration, value.clone()));
                    tag_versions.insert(tag, value);
                } else if persist_tags {
                    let value = match &new_version {
                        Some(value) => value.clone(),
                        None => new_version.insert(random_bytes()?).clone(),
                    };
                    version.set(value.clone());
                    known.insert(tag.clone(), (expiration, value.clone()));
                    tag_versions.insert(tag.clone(), value);
                    new_tags.insert(tag, version);
                } else {
                    tag_versions.insert(tag, Value::Null);
                }
            }
        }

        if !new_tags.is_empty() {
            self.save_tags(new_tags);
        }

        let mut known = lock(&self.known_tag_versions);
        while known
            .first()
            .is_some_and(|(_, (expiration, _))| now > *expiration)
        {
            known.shift_remove_index(0);
        }

        Ok(tag_versions)
    }

    /// `$saveTags($tagsAdapter, $tags)`: saves the new tag versions, which
    /// never expire.
    fn save_tags(&self, mut tags: IndexMap<Vec<u8>, CacheItem>) -> bool {
        tags.sort_keys();
        for mut version in tags.into_values() {
            version.expiry = Some(0.0);
            self.tags.save_deferred(&version);
        }
        self.tags.commit()
    }
}

impl CacheItemPoolInterface for TagAwareAdapter {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        let mut items = self.get_items(&[key])?;
        Ok(if items.is_empty() {
            CacheItem::with_key(key)
        } else {
            items.swap_remove(0)
        })
    }

    /// `getItems($keys)`: the items pool's items; those whose tags have
    /// another version now are misses.
    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        for key in keys {
            validate_item_key(key)?;
        }
        let commit = {
            let deferred = lock(&self.deferred);
            keys.iter()
                .any(|key| !key.is_empty() && deferred.contains_key(*key))
        };
        if commit {
            self.commit();
        }

        let mut items = self.pool.get_items(keys)?;

        let mut item_tags: IndexMap<Vec<u8>, Versions> = IndexMap::new();
        let mut tag_keys: Vec<Vec<u8>> = Vec::new();
        for item in &items {
            match item.metadata.get().get(&Key::from(METADATA_TAGS)) {
                Some(tags) if !matches!(tags, Value::Null) => {
                    item_tags.insert(item.get_key().to_vec(), versions_of(tags));
                }
                _ => {
                    // BC with pools populated before v6.1
                    let key = concat(LEGACY_TAGS_PREFIX, item.get_key());
                    if !tag_keys.contains(&key) {
                        tag_keys.push(key);
                    }
                }
            }
        }

        if !tag_keys.is_empty() {
            let ids: Vec<&[u8]> = tag_keys.iter().map(Vec::as_slice).collect();
            for item in self.pool.get_items(&ids)? {
                if item.is_hit() {
                    let key = item.get_key()[LEGACY_TAGS_PREFIX.len()..].to_vec();
                    let value = item.get();
                    let tags = if value.is_truthy() {
                        versions_of(&value)
                    } else {
                        Versions::new()
                    };
                    item_tags.insert(key, tags);
                }
            }
        }

        let tag_versions = self.get_tag_versions(&item_tags, false)?;
        item_tags.retain(|_, tags| {
            tags.iter().all(|(tag, version)| {
                tag_versions
                    .get(tag)
                    .is_some_and(|current| current.identical(version))
            })
        });

        // $setCacheItemTags
        for item in &mut items {
            item.is_taggable = true;
            if let Some(tags) = item_tags.get(item.get_key()) {
                let mut metadata = item.metadata.get();
                let names: PhpArray = tags
                    .keys()
                    .map(|tag| {
                        (
                            Key::from_bytes(tag),
                            Value::String(PhpString::from(tag.clone())),
                        )
                    })
                    .collect();
                metadata.insert(METADATA_TAGS, Value::Array(names));
                item.metadata.set(metadata);
            } else {
                item.value = Value::Null;
                item.is_hit = false;
                item.metadata.set(PhpArray::new());
            }
        }

        Ok(items)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        Ok(self.get_item(key)?.is_hit())
    }

    fn clear(&self) -> bool {
        self.clear_prefix(b"")
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_items(&[key])
    }

    /// `deleteItems($keys)`: also deletes the tags items had before
    /// Symfony 6.1.
    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        for key in keys {
            validate_item_key(key)?;
        }
        let legacy: Vec<Vec<u8>> = keys
            .iter()
            .filter(|key| !key.is_empty())
            .map(|key| concat(LEGACY_TAGS_PREFIX, key))
            .collect();
        let mut all: Vec<&[u8]> = keys.to_vec();
        all.extend(legacy.iter().map(Vec::as_slice));
        let result = self.pool.delete_items(&all)?;
        lock(&self.deferred).retain(|key, _| !keys.contains(&key.as_slice()));
        Ok(result)
    }

    fn save(&self, item: &CacheItem) -> bool {
        if validate_item_key(item.get_key()).is_err() {
            return false;
        }
        lock(&self.deferred).insert(item.get_key().to_vec(), item.clone());
        self.commit()
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        if validate_item_key(item.get_key()).is_err() {
            return false;
        }
        lock(&self.deferred).insert(item.get_key().to_vec(), item.clone());
        true
    }

    /// `commit()`: saves the deferred items with the current versions of
    /// their tags (new tags get one).
    fn commit(&self) -> bool {
        let mut items = lock(&self.deferred).clone();
        if items.is_empty() {
            return true;
        }

        // $getTagsByKey
        let mut tags_by_key: IndexMap<Vec<u8>, Versions> = IndexMap::new();
        for (key, item) in &items {
            let tags = item
                .new_metadata
                .get(&Key::from(METADATA_TAGS))
                .map_or_else(Versions::new, versions_of);
            tags_by_key.insert(key.clone(), tags);
            item.metadata.set(item.new_metadata.clone());
        }

        let Ok(tag_versions) = self.get_tag_versions(&tags_by_key, true) else {
            return false;
        };
        // $setTagVersions
        for item in items.values_mut() {
            let own = item
                .new_metadata
                .get(&Key::from(METADATA_TAGS))
                .map_or_else(Versions::new, versions_of);
            let kept: Versions = tag_versions
                .iter()
                .filter(|(tag, _)| own.contains_key(*tag))
                .map(|(tag, version)| (tag.clone(), version.clone()))
                .collect();
            item.new_metadata
                .insert(METADATA_TAGS, Value::Array(to_array(&kept)));
        }

        let mut ok = true;
        for (key, item) in &items {
            if self.pool.save_deferred(item) {
                lock(&self.deferred).shift_remove(key);
            } else {
                ok = false;
            }
        }
        self.pool.commit() && ok
    }
}

impl AdapterInterface for TagAwareAdapter {
    fn as_cache(
        &self,
    ) -> Option<&dyn symfony_cache_contracts::CacheInterface<Item = crate::CacheItem>> {
        Some(self)
    }

    /// `clear($prefix)`: drops the deferred items with the prefix (all of
    /// them for `""`) and clears the items pool.
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        if !prefix.is_empty() {
            lock(&self.deferred).retain(|key, _| !key.starts_with(prefix));
            return self.pool.clear_prefix(prefix);
        }
        lock(&self.deferred).clear();
        self.pool.clear()
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn prune_pool(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    fn reset_pool(&self) {
        ResettableInterface::reset(self);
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
}

impl TagAwareAdapterInterface for TagAwareAdapter {
    /// `invalidateTags($tags)`: deletes the versions of the tags.
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        let mut ids: Vec<Vec<u8>> = Vec::with_capacity(tags.len());
        for &tag in tags {
            CacheItem::validate_key_bytes(tag)?;
            lock(&self.known_tag_versions).shift_remove(tag);
            ids.push(concat(tag, TAGS_PREFIX));
        }
        if tags.is_empty() {
            return Ok(true);
        }
        let ids: Vec<&[u8]> = ids.iter().map(Vec::as_slice).collect();
        self.tags.delete_items(&ids)
    }
}

impl CacheInterface for TagAwareAdapter {
    type Item = CacheItem;

    /// `get()` (`ContractsTrait::doGet()`).
    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        let logger = lock(&self.logger).clone();
        let wrapper = lock(&self.callback_wrapper).clone();
        contracts_trait::do_get(
            self,
            Self::CLASS,
            &self.computing,
            logger.as_deref(),
            key,
            callback,
            beta,
            metadata,
            wrapper.as_ref().map(|wrapper| Wrapping {
                wrapper,
                chain: None,
            }),
        )
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_item(key)
    }
}

impl TagAwareCacheInterface for TagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        TagAwareAdapterInterface::invalidate_tags(self, tags)
    }
}

impl NamespacedPoolInterface for TagAwareAdapter {
    /// `withSubNamespace($namespace)`: a clone over the items pool's
    /// sub-namespace, sharing the known tag versions; a
    /// `BadMethodCallException` when the items pool has no namespaces.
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
        Ok(Self {
            pool: pool?,
            tags: Arc::clone(&self.tags),
            known_tag_versions_ttl: self.known_tag_versions_ttl,
            deferred: Mutex::new(IndexMap::new()),
            known_tag_versions: Arc::clone(&self.known_tag_versions),
            logger: Mutex::new(lock(&self.logger).clone()),
            computing: Mutex::new(lock(&self.computing).clone()),
            callback_wrapper: Mutex::new(lock(&self.callback_wrapper).clone()),
        })
    }
}

impl PruneableInterface for TagAwareAdapter {
    /// `prune()`: the items pool's, `false` when it cannot prune.
    fn prune(&self) -> bool {
        self.pool.prune_pool().unwrap_or(false)
    }
}

impl ResettableInterface for TagAwareAdapter {
    fn reset(&self) {
        self.reset_with(false);
    }

    /// `reset($shutdown)`: commits, then forgets the known tag versions and
    /// the deferred items (also when the commit failed) and resets both
    /// pools.
    fn reset_with(&self, shutdown: bool) {
        self.commit();
        lock(&self.known_tag_versions).clear();
        lock(&self.deferred).clear();
        forward_reset(&*self.pool, shutdown);
        forward_reset(&*self.tags, shutdown);
    }
}

impl Drop for TagAwareAdapter {
    /// `__destruct()`: commits the deferred items.
    fn drop(&mut self) {
        self.commit();
    }
}

/// The classes and interfaces a `TagAwareAdapter` is an instance of.
pub const TAG_AWARE_ADAPTER_TYPES: &[&str] = &[
    TagAwareAdapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface",
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
    "Symfony\\Component\\Cache\\PruneableInterface",
];

/// A `TagAwareAdapter` as a PHP object (a container service), with the
/// PHP values of its items pool and tags pool: its `(array)` cast gives
/// them as the private properties `pool` and `tags`.
#[derive(Debug)]
pub struct TagAwareAdapterObject {
    /// The adapter.
    pub adapter: Arc<TagAwareAdapter>,
    /// `$this->pool`, as the PHP value it was made from.
    pub pool: Value,
    /// `$this->tags`, as the PHP value it was made from.
    pub tags: Value,
}

impl php2rs_compatibility_tools::value::PhpObject for TagAwareAdapterObject {
    fn class(&self) -> &str {
        TagAwareAdapter::CLASS
    }

    fn properties(&self) -> PhpArray {
        let private = |name: &str| {
            Key::from_bytes(format!("\0{}\0{name}", TagAwareAdapter::CLASS).as_bytes())
        };
        let mut properties = PhpArray::new();
        properties.insert(private("pool"), self.pool.clone());
        properties.insert(private("tags"), self.tags.clone());
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        TAG_AWARE_ADAPTER_TYPES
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
            "invalidateTags",
            "prune",
            "reset",
            "setCallbackWrapper",
            "setLogger",
            "withSubNamespace",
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
        let list = || -> Vec<Vec<u8>> {
            match arguments.first() {
                Some(Value::Array(values)) => values.values().map(bytes).collect(),
                _ => Vec::new(),
            }
        };
        let first = || arguments.first().map_or_else(Vec::new, bytes);
        let thrown = |e: Throwable| crate::abstract_adapter::to_thrown(&e);
        let adapter = &*self.adapter;
        Some(match name.to_ascii_lowercase().as_str() {
            "clear" => Ok(Value::Bool(adapter.clear_prefix(&first()))),
            "commit" => Ok(Value::Bool(CacheItemPoolInterface::commit(adapter))),
            "prune" => Ok(Value::Bool(PruneableInterface::prune(adapter))),
            "reset" => {
                adapter.reset_with(arguments.first().is_some_and(Value::is_truthy));
                Ok(Value::Null)
            }
            "setcallbackwrapper" => contracts_trait::call_set_callback_wrapper(
                TagAwareAdapter::CLASS,
                arguments,
                |wrapper| adapter.set_callback_wrapper(wrapper),
            ),
            "setlogger" => {
                if let Some(Value::Object(logger)) = arguments.first() {
                    adapter.set_logger(Arc::new(crate::abstract_adapter::ObjectLogger(
                        logger.clone(),
                    )));
                }
                Ok(Value::Null)
            }
            "withsubnamespace" => adapter
                .with_sub_namespace(&first())
                .map(|adapter| {
                    Value::new_object(Self {
                        adapter: Arc::new(adapter),
                        pool: self.pool.clone(),
                        tags: self.tags.clone(),
                    })
                })
                .map_err(thrown),
            "hasitem" => CacheItemPoolInterface::has_item(adapter, &first())
                .map(Value::Bool)
                .map_err(thrown),
            "deleteitem" => CacheItemPoolInterface::delete_item(adapter, &first())
                .map(Value::Bool)
                .map_err(thrown),
            "deleteitems" => {
                let keys = list();
                let keys: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
                CacheItemPoolInterface::delete_items(adapter, &keys)
                    .map(Value::Bool)
                    .map_err(thrown)
            }
            "invalidatetags" => {
                let tags = list();
                let tags: Vec<&[u8]> = tags.iter().map(Vec::as_slice).collect();
                TagAwareAdapterInterface::invalidate_tags(adapter, &tags)
                    .map(Value::Bool)
                    .map_err(thrown)
            }
            _ => return crate::object_methods::call_contract_method(adapter, name, arguments),
        })
    }
}
