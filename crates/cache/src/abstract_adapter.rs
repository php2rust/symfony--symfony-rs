//! Port of Symfony\Component\Cache\Adapter\AbstractAdapter.php, with the
//! traits it uses: `AbstractAdapterTrait` (ids, namespaces and their
//! versions, deferred items, the PSR-6 methods) and `ContractsTrait`
//! (`get()` with its metadata, in [`crate::contracts_trait`]).
//!
//! A storage is a [`Backend`] (the abstract `doFetch()`, `doHave()`,
//! `doClear()`, `doDelete()` and `doSave()`); [`AbstractAdapter`] holds one.
//! The bound closures `$createCacheItem` and `$mergeByLifetime` are
//! methods. `doSave()` gives a boolean (the ported backends never give
//! the list of failed ids). `createSystemCache()` gives the
//! `PhpFilesAdapter`, as upstream does on the command line with PHP's
//! default `apc.enable_cli=0`: the system cache does not use the `APCu`
//! store of [`crate::php_apcu`]. Keys are checked as upstream checks them with
//! assertions enabled (`zend.assertions = 1`, the test setting).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/AbstractAdapter.php Traits/AbstractAdapterTrait.php Traits/ContractsTrait.php

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use psr_log::LoggerInterface;
use sha2::Digest as _;
use symfony_cache_contracts::{CacheInterface, Callback, METADATA_EXPIRY, NamespacedPoolInterface};

use crate::abstract_tag_aware_adapter::TagStorage;
use crate::cache_item::{CacheItem, microtime};
use crate::contracts_trait::CallbackWrapper;
use crate::exception::Exception;
use crate::php_files_adapter::PhpFiles;
use crate::value_wrapper::{self, Packed, ValueWrapper};
use crate::{PruneableInterface, ResettableInterface, contracts_trait};

/// `AbstractAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\AbstractAdapter";

/// The storage an [`AbstractAdapter`] works on: the methods a subclass
/// implements.
pub trait Backend: Send + Sync + Sized {
    /// `static::class`.
    const CLASS: &'static str;

    /// `static::NS_SEPARATOR`.
    const NS_SEPARATOR: u8 = b':';

    /// `$this->maxIdLength`: the longest id, or no limit.
    fn max_id_length(&self) -> Option<usize> {
        None
    }

    /// `doFetch($ids)`: the hits, by id.
    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable>;

    /// `doHave($id)`.
    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable>;

    /// `doClear($namespace)`: deletes the items whose id starts with the
    /// namespace.
    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable>;

    /// `doDelete($ids)`.
    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable>;

    /// `doSave($values, $lifetime)`: `true` when every value was saved.
    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable>;

    /// The key that an override of `getId()` gives before the parent's
    /// `getId()` (`DoctrineDbalAdapter` encodes some keys for
    /// PostgreSQL, `Psr16Adapter` those that look like a sub-namespace); `None` keeps the key.
    ///
    /// # Errors
    ///
    /// What finding out the encoding throws.
    fn encode_key(&self, _key: &[u8]) -> Result<Option<Vec<u8>>, Throwable> {
        Ok(None)
    }

    /// The namespace that an override of `withSubNamespace()` gives to the
    /// parent's (`Psr16Adapter`); `None` keeps it.
    fn encode_sub_namespace(&self, _namespace: &[u8]) -> Option<Vec<u8>> {
        None
    }

    /// The storage of an `AbstractTagAwareAdapter`, which stores the
    /// tags beside the values; `None` for an `AbstractAdapter`.
    fn tag_storage(&self) -> Option<&dyn TagStorage> {
        None
    }

    /// `prune()` when the storage implements `PruneableInterface`, else
    /// `None`.
    fn prune_storage(&self) -> Option<bool> {
        None
    }

    /// The `reset($shutdown)` of a class that overrides it without a call of
    /// the parent's (`Psr16Adapter`); `false` for the other classes.
    fn reset_instead(&self, _shutdown: bool) -> bool {
        false
    }

    /// What `reset(true)` closes: the connections that the storage can open
    /// again.
    fn close_on_shutdown(&self) {}

    /// The copy `clone` makes (`withSubNamespace()`).
    #[must_use]
    fn duplicate(&self) -> Self;
}

#[derive(Debug, Clone)]
pub(crate) struct State {
    /// `$this->rootNamespace`.
    pub(crate) root_namespace: Vec<u8>,
    pub(crate) namespace: Vec<u8>,
    pub(crate) default_lifetime: i64,
    namespace_version: Vec<u8>,
    versioning_is_enabled: bool,
    pub(crate) deferred: IndexMap<Vec<u8>, CacheItem>,
    ids: IndexMap<Vec<u8>, Vec<u8>>,
}

/// `abstract class AbstractAdapter` over a [`Backend`].
pub struct AbstractAdapter<B: Backend> {
    backend: B,
    state: Mutex<State>,
    logger: Mutex<Option<Arc<dyn LoggerInterface>>>,
    /// `$this->computing`: the keys `get()` is computing.
    computing: Mutex<HashSet<Vec<u8>>>,
    /// `$this->callbackWrapper`.
    callback_wrapper: Mutex<Option<CallbackWrapper>>,
}

impl<B: Backend> std::fmt::Debug for AbstractAdapter<B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(B::CLASS).finish_non_exhaustive()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn bytes(text: &[u8]) -> Value {
    Value::String(PhpString::from(text.to_vec()))
}

pub(crate) fn shown(text: &[u8]) -> String {
    String::from_utf8_lossy(text).into_owned()
}

/// `base64_encode(substr(hash('sha256', $text, true), 0, 16))`.
fn short_hash(text: &[u8]) -> Vec<u8> {
    let hash = sha2::Sha256::digest(text);
    php2rs_compatibility_tools::value::base64::encode(&hash[..16]).into_bytes()
}

/// `mt_rand()`: a random integer in `[0, 2^31 - 1]`.
fn mt_rand() -> i64 {
    let mut buf = [0u8; 4];
    // without a source of randomness the version is still new enough
    // for clear(): it only has to differ from the last one
    if getrandom::fill(&mut buf).is_err() {
        return php2rs_compatibility_tools::value::clock::time() & 0x7fff_ffff;
    }
    i64::from(u32::from_le_bytes(buf) & 0x7fff_ffff)
}

impl AbstractAdapter<PhpFiles> {
    /// `AbstractAdapter::createSystemCache($namespace, $defaultLifetime,
    /// $version, $directory, $logger)`: a `PhpFilesAdapter` in append-only
    /// mode, as with `OPcache` and a directory that is writable, or on the
    /// command line without `apc.enable_cli` (so `$version` is not used).
    /// `ApcuAdapter` is not put in front of it.
    pub fn create_system_cache(
        namespace: &[u8],
        default_lifetime: i64,
        _version: &[u8],
        directory: &[u8],
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self, Throwable> {
        let opcache = Self::create(namespace, default_lifetime, Some(directory), true)?;
        if let Some(logger) = logger {
            opcache.set_logger(logger);
        }
        Ok(opcache)
    }
}

impl<B: Backend> AbstractAdapter<B> {
    /// `parent::__construct($namespace, $defaultLifetime)`.
    pub fn new(backend: B, namespace: &[u8], default_lifetime: i64) -> Result<Self, Throwable> {
        let sep = B::NS_SEPARATOR;
        let mut prefixed = Vec::new();
        if !namespace.is_empty() {
            if namespace.contains(&sep) {
                if namespace.windows(2).any(|w| w == [sep, sep]) {
                    return Err(Exception::invalid_argument(format!(
                        "Cache namespace \"{}\" contains empty sub-namespace.",
                        shown(namespace)
                    )));
                }
                let joined: Vec<u8> = namespace.iter().copied().filter(|&c| c != sep).collect();
                CacheItem::validate_key_bytes(&joined)?;
            } else {
                CacheItem::validate_key_bytes(namespace)?;
            }
            prefixed = namespace.to_vec();
            prefixed.push(sep);
        }
        if let Some(max) = backend.max_id_length()
            && namespace.len() + 24 > max
        {
            return Err(Exception::invalid_argument(format!(
                "Namespace must be {} chars max, {} given (\"{}\").",
                max.saturating_sub(24),
                namespace.len(),
                shown(namespace)
            )));
        }
        Ok(Self {
            backend,
            state: Mutex::new(State {
                root_namespace: prefixed.clone(),
                namespace: prefixed,
                default_lifetime,
                namespace_version: Vec::new(),
                versioning_is_enabled: false,
                deferred: IndexMap::new(),
                ids: IndexMap::new(),
            }),
            logger: Mutex::new(None),
            computing: Mutex::new(HashSet::new()),
            callback_wrapper: Mutex::new(None),
        })
    }

    /// The storage.
    pub const fn backend(&self) -> &B {
        &self.backend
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

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.state)
    }

    /// `CacheItem::log($this->logger, $message, $context)` with
    /// `'cache-adapter' => get_debug_type($this)`.
    pub(crate) fn log(
        &self,
        message: &str,
        mut pairs: Vec<(&str, Value)>,
        error: Option<&Throwable>,
    ) {
        let logger = lock(&self.logger).clone();
        if let Some(error) = error {
            pairs.push(("exception", Value::from(error.to_string())));
        }
        pairs.push(("cache-adapter", Value::from(B::CLASS)));
        // without a logger, a silenced E_USER_WARNING
        let _ = CacheItem::log(logger.as_deref(), message, pairs);
    }

    /// `self::formatNamespaceVersion($value)`.
    fn format_namespace_version(value: i64) -> Vec<u8> {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "pack('V') keeps the low 32 bits"
        )]
        let packed = (value as u32).to_le_bytes();
        let mut encoded = php2rs_compatibility_tools::value::base64::encode(&packed).into_bytes();
        // substr_replace(..., NS_SEPARATOR, 5): the rest from offset 5
        encoded.truncate(5);
        encoded.push(B::NS_SEPARATOR);
        for c in &mut encoded {
            if *c == b'/' {
                *c = b'_';
            }
        }
        encoded
    }

    fn save_namespace_version(&self, root: &[u8], version: &[u8]) -> Result<bool, Throwable> {
        let mut id = vec![B::NS_SEPARATOR];
        id.extend_from_slice(root);
        self.backend
            .do_save(&[(id, Packed::Value(bytes(version)))], 0)
    }

    fn fetch_namespace_version(&self, root: &[u8]) -> Result<Option<Vec<u8>>, Throwable> {
        let mut id = vec![B::NS_SEPARATOR];
        id.extend_from_slice(root);
        let mut version = None;
        for (_, value) in self.backend.do_fetch(&[id])? {
            if let Packed::Value(v) = value {
                version = Some(v.to_php_string().unwrap_or_default().as_bytes().to_vec());
            }
        }
        Ok(version)
    }

    /// `getId($key)`. Errs for a key that an `AbstractTagAwareAdapter`
    /// reserves for its tags.
    pub(crate) fn get_id(&self, state: &mut State, key: &[u8]) -> Result<Vec<u8>, Throwable> {
        if self.is_reserved(key) {
            return Err(Exception::invalid_argument(format!(
                "Cache key \"{}\" is reserved to store tags.",
                shown(key)
            )));
        }
        self.get_id_in(state, key, None)
    }

    /// `getId($key, $namespace)`: the id under another namespace than
    /// the pool's (`None`).
    pub(crate) fn get_id_in(
        &self,
        state: &mut State,
        key: &[u8],
        namespace: Option<&[u8]>,
    ) -> Result<Vec<u8>, Throwable> {
        let encoded = self.backend.encode_key(key)?;
        let key = encoded.as_deref().unwrap_or(key);
        let mut namespace = namespace.map_or_else(|| state.namespace.clone(), <[u8]>::to_vec);
        if !state.namespace_version.is_empty() {
            namespace.extend_from_slice(&state.namespace_version);
        } else if state.versioning_is_enabled {
            let root = state.root_namespace.clone();
            state.ids.clear();
            state.namespace_version = vec![b'1', B::NS_SEPARATOR];
            let result = (|| {
                if let Some(version) = self.fetch_namespace_version(&root)? {
                    state.namespace_version = version;
                }
                if state.namespace_version == [b'1', B::NS_SEPARATOR] {
                    state.namespace_version = Self::format_namespace_version(
                        php2rs_compatibility_tools::value::clock::time(),
                    );
                    return self.save_namespace_version(&root, &state.namespace_version);
                }
                Ok(true)
            })();
            match result {
                Ok(true) => {}
                Ok(false) => self.log("Failed to save the new namespace.", Vec::new(), None),
                Err(e) => self.log(
                    &format!("Failed to save the new namespace: {e}"),
                    Vec::new(),
                    Some(&e),
                ),
            }
            namespace.extend_from_slice(&state.namespace_version);
        }

        let id = if let Some(id) = state.ids.get(key) {
            id.clone()
        } else {
            CacheItem::validate_key_bytes(key)?;
            state.ids.insert(key.to_vec(), key.to_vec());
            if state.ids.len() > 1000 {
                // stop memory leak if there are many keys
                state.ids.drain(..500);
            }
            let Some(max) = self.backend.max_id_length() else {
                namespace.extend_from_slice(key);
                return Ok(namespace);
            };
            let mut full = namespace.clone();
            full.extend_from_slice(key);
            if full.len() <= max {
                return Ok(full);
            }
            // The hash must resist collisions, or two keys could share the same id
            let mut id = short_hash(key);
            let cut = id.len().saturating_sub(state.namespace_version.len() + 2);
            id.truncate(cut);
            id.push(B::NS_SEPARATOR);
            state.ids.insert(key.to_vec(), id.clone());
            id
        };
        namespace.extend_from_slice(&id);
        if let Some(max) = self.backend.max_id_length()
            && namespace.len() > max
        {
            return Ok(short_hash(&namespace));
        }
        Ok(namespace)
    }

    /// `$createCacheItem($key, $value, $isHit)`, with `unpack()`; an
    /// `AbstractTagAwareAdapter`'s for a tag storage.
    fn create_cache_item(&self, key: &[u8], value: Option<Packed>, is_hit: bool) -> CacheItem {
        if self.backend.tag_storage().is_some() {
            return crate::abstract_tag_aware_adapter::create_cache_item(key, value, is_hit);
        }
        let mut item = CacheItem::with_key(key);
        item.is_hit = is_hit;
        match value {
            None => {}
            Some(Packed::Wrapped(wrapper)) => {
                item.value = wrapper.value;
                item.metadata = wrapper.metadata.into();
            }
            Some(Packed::Value(value)) => {
                if let Some((value, metadata)) = value_wrapper::unpack_legacy(&value) {
                    item.value = value;
                    item.metadata = metadata.into();
                } else {
                    item.value = value;
                }
            }
        }
        item
    }

    /// `$mergeByLifetime($deferred, ...)`: the items to save by lifetime,
    /// and the ids of those that expired already.
    #[expect(
        clippy::type_complexity,
        reason = "the two arrays of upstream's closure"
    )]
    fn merge_by_lifetime(
        &self,
        state: &mut State,
        deferred: IndexMap<Vec<u8>, CacheItem>,
    ) -> Result<(IndexMap<i64, Vec<(Vec<u8>, Packed)>>, Vec<Vec<u8>>), Throwable> {
        let mut by_lifetime: IndexMap<i64, Vec<(Vec<u8>, Packed)>> = IndexMap::new();
        let now = microtime();
        let mut expired_ids = Vec::new();
        for (key, item) in deferred {
            let ttl = match item.expiry {
                None => state.default_lifetime.max(0),
                Some(0.0) => 0,
                Some(expiry) => {
                    #[expect(clippy::cast_possible_truncation, reason = "PHP's (int)")]
                    let ttl = (0.1 + expiry - now) as i64;
                    if ttl <= 0 {
                        expired_ids.push(self.get_id(state, &key)?);
                        continue;
                    }
                    ttl
                }
            };
            let id = self.get_id(state, &key)?;
            let entries = by_lifetime.entry(ttl).or_default();
            let packed = pack(&item);
            match entries.iter_mut().find(|(i, _)| *i == id) {
                Some(entry) => entry.1 = packed,
                None => entries.push((id, packed)),
            }
        }
        Ok((by_lifetime, expired_ids))
    }

    pub(crate) fn log_save_failure(
        &self,
        state: &State,
        id: &[u8],
        value: &Packed,
        error: Option<&Throwable>,
    ) {
        let message = format!(
            "Failed to save key \"{{key}}\" of type {}{}",
            value.debug_type(),
            error.map_or_else(|| ".".to_owned(), |e| format!(": {e}"))
        );
        let key = id.get(state.root_namespace.len()..).unwrap_or_default();
        self.log(&message, vec![("key", bytes(key))], error);
    }

    /// `$this->doDelete($expiredIds)` of `commit()`, whose error is logged.
    pub(crate) fn delete_expired(&self, expired_ids: &[Vec<u8>]) -> bool {
        self.backend.do_delete(expired_ids).unwrap_or_else(|e| {
            self.log(
                &format!("Failed to delete expired items: {e}"),
                Vec::new(),
                Some(&e),
            );
            false
        })
    }

    pub(crate) fn commit_locked(&self, state: &mut State) -> bool {
        if let Some(storage) = self.backend.tag_storage() {
            return self.commit_tagged(state, storage);
        }
        let mut ok = true;
        let deferred = std::mem::take(&mut state.deferred);
        let Ok((by_lifetime, expired_ids)) = self.merge_by_lifetime(state, deferred) else {
            return false;
        };
        if !expired_ids.is_empty() {
            ok = self.delete_expired(&expired_ids);
        }
        let mut retry: Vec<(i64, Vec<u8>, Packed)> = Vec::new();
        for (lifetime, values) in &by_lifetime {
            let result = self.backend.do_save(values, *lifetime);
            if matches!(result, Ok(true)) {
                continue;
            }
            if values.len() == 1 {
                ok = false;
                let (id, value) = &values[0];
                self.log_save_failure(state, id, value, result.as_ref().err());
            } else {
                retry.extend(
                    values
                        .iter()
                        .map(|(id, v)| (*lifetime, id.clone(), v.clone())),
                );
            }
        }
        // When bulk-save failed, retry each item individually
        for (lifetime, id, value) in retry {
            let result = self
                .backend
                .do_save(&[(id.clone(), value.clone())], lifetime);
            if matches!(result, Ok(true)) {
                continue;
            }
            ok = false;
            self.log_save_failure(state, &id, &value, result.as_ref().err());
        }
        ok
    }

    /// `getId($key)`, which is protected: upstream's tests call it with
    /// reflection. Errs with an `InvalidArgumentException` for an invalid
    /// key.
    pub fn id(&self, key: &[u8]) -> Result<Vec<u8>, Throwable> {
        let mut state = self.state();
        self.get_id(&mut state, key)
    }

    /// `enableVersioning($enable)`: the previous state.
    pub fn enable_versioning(&self, enable: bool) -> bool {
        let mut state = self.state();
        let was_enabled = state.versioning_is_enabled;
        state.versioning_is_enabled = enable;
        state.namespace_version.clear();
        state.ids.clear();
        was_enabled
    }

    /// `clear($prefix)`.
    pub fn clear_with_prefix(&self, prefix: &[u8]) -> bool {
        let mut state = self.state();
        let mut cleared = state.versioning_is_enabled;
        let namespace_to_clear = if cleared {
            state.deferred.clear();
            let root = state.root_namespace.clone();
            let mut version_to_clear = state.namespace_version.clone();
            if version_to_clear.is_empty()
                && let Ok(Some(version)) = self.fetch_namespace_version(&root)
            {
                version_to_clear = version;
            }
            let mut namespace_to_clear = root.clone();
            namespace_to_clear.extend_from_slice(&version_to_clear);
            let namespace_version = Self::format_namespace_version(mt_rand());
            match self.save_namespace_version(&root, &namespace_version) {
                Ok(true) => {
                    state.namespace_version = namespace_version;
                    state.ids.clear();
                }
                Ok(false) => {
                    cleared = false;
                    self.log("Failed to save the new namespace.", Vec::new(), None);
                }
                Err(e) => {
                    cleared = false;
                    self.log(
                        &format!("Failed to save the new namespace: {e}"),
                        Vec::new(),
                        Some(&e),
                    );
                }
            }
            namespace_to_clear
        } else if prefix
            .iter()
            .any(|&c| !(c.is_ascii_alphanumeric() || b"-+.:_".contains(&c)))
        {
            self.log(
                "Failed to clear the cache: Namespace-prefix contains invalid characters.",
                Vec::new(),
                None,
            );
            return false;
        } else {
            state.deferred.retain(|key, _| !key.starts_with(prefix));
            let mut namespace = state.namespace.clone();
            namespace.extend_from_slice(prefix);
            namespace
        };
        drop(state);
        match self.backend.do_clear(&namespace_to_clear) {
            Ok(done) => done || cleared,
            Err(e) => {
                self.log(
                    &format!("Failed to clear the cache: {e}"),
                    Vec::new(),
                    Some(&e),
                );
                false
            }
        }
    }
}

/// `pack()`: the value, or a wrapper with the new metadata and the
/// expiry.
fn pack(item: &CacheItem) -> Packed {
    if item.new_metadata.is_empty() {
        return Packed::Value(item.value.clone());
    }
    let mut metadata = item.new_metadata.clone();
    if metadata.get(&Key::from(METADATA_EXPIRY)).is_none() {
        metadata.insert(
            METADATA_EXPIRY,
            item.expiry.map_or(Value::Null, Value::Float),
        );
    }
    Packed::Wrapped(ValueWrapper::new(item.value.clone(), metadata))
}

impl<B: Backend> CacheItemPoolInterface for AbstractAdapter<B> {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        let mut state = self.state();
        let id = self.get_id(&mut state, key)?;
        if state.deferred.contains_key(key) {
            self.commit_locked(&mut state);
        }
        drop(state);
        match self.backend.do_fetch(std::slice::from_ref(&id)) {
            Ok(values) => {
                let value = values.into_iter().last().map(|(_, v)| v);
                let is_hit = value.is_some();
                Ok(self.create_cache_item(key, value, is_hit))
            }
            Err(e) => {
                self.log(
                    &format!("Failed to fetch key \"{{key}}\": {e}"),
                    vec![("key", bytes(key))],
                    Some(&e),
                );
                Ok(self.create_cache_item(key, None, false))
            }
        }
    }

    /// `getItems($keys)`: the hits in the order the storage gives them,
    /// then the misses.
    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        let mut state = self.state();
        let mut ids = Vec::with_capacity(keys.len());
        let mut commit = false;
        for &key in keys {
            ids.push(self.get_id(&mut state, key)?);
            commit = commit || state.deferred.contains_key(key);
        }
        if commit {
            self.commit_locked(&mut state);
        }
        drop(state);
        let fetched = match self.backend.do_fetch(&ids) {
            Ok(values) => values,
            Err(e) => {
                let list: PhpArray = keys
                    .iter()
                    .enumerate()
                    .map(|(i, k)| (i64::try_from(i).unwrap_or(i64::MAX), bytes(k)))
                    .collect();
                self.log(
                    &format!("Failed to fetch items: {e}"),
                    vec![("keys", Value::Array(list))],
                    Some(&e),
                );
                Vec::new()
            }
        };
        // array_combine($ids, $keys)
        let mut by_id: IndexMap<Vec<u8>, Vec<u8>> = IndexMap::new();
        for (id, key) in ids.into_iter().zip(keys) {
            by_id.insert(id, key.to_vec());
        }
        let mut items = Vec::with_capacity(by_id.len());
        for (id, value) in fetched {
            let Some(key) = by_id.shift_remove(&id) else {
                let known: Vec<String> = by_id.values().map(|k| shown(k)).collect();
                let e = Exception::invalid_argument(format!(
                    "Could not match value id \"{}\" to keys \"{}\".",
                    shown(&id),
                    known.join("\", \"")
                ));
                let list: PhpArray = by_id
                    .values()
                    .enumerate()
                    .map(|(i, k)| (i64::try_from(i).unwrap_or(i64::MAX), bytes(k)))
                    .collect();
                self.log(
                    &format!("Failed to fetch items: {e}"),
                    vec![("keys", Value::Array(list))],
                    Some(&e),
                );
                break;
            };
            items.push(self.create_cache_item(&key, Some(value), true));
        }
        for key in by_id.into_values() {
            items.push(self.create_cache_item(&key, None, false));
        }
        Ok(items)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        let mut state = self.state();
        let id = self.get_id(&mut state, key)?;
        if state.deferred.contains_key(key) {
            self.commit_locked(&mut state);
        }
        drop(state);
        match self.backend.do_have(&id) {
            Ok(has) => Ok(has),
            Err(e) => {
                self.log(
                    &format!("Failed to check if key \"{{key}}\" is cached: {e}"),
                    vec![("key", bytes(key))],
                    Some(&e),
                );
                Ok(false)
            }
        }
    }

    fn clear(&self) -> bool {
        self.clear_with_prefix(b"")
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_items(&[key])
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        let mut state = self.state();
        let mut ids: IndexMap<Vec<u8>, Vec<u8>> = IndexMap::new();
        for &key in keys {
            let id = self.get_id(&mut state, key)?;
            ids.insert(key.to_vec(), id);
        }
        state.deferred.retain(|key, _| !ids.contains_key(key));
        drop(state);
        if let Some(storage) = self.backend.tag_storage() {
            return Ok(self.delete_tagged(&ids, storage));
        }
        let all: Vec<Vec<u8>> = ids.values().cloned().collect();
        if matches!(self.backend.do_delete(&all), Ok(true)) {
            return Ok(true);
        }
        let mut ok = true;
        // When bulk-delete failed, retry each item individually
        for (key, id) in ids {
            let result = self.backend.do_delete(&[id]);
            if matches!(result, Ok(true)) {
                continue;
            }
            let error = result.err();
            let message = format!(
                "Failed to delete key \"{{key}}\"{}",
                error
                    .as_ref()
                    .map_or_else(|| ".".to_owned(), |e| format!(": {e}"))
            );
            self.log(&message, vec![("key", bytes(&key))], error.as_ref());
            ok = false;
        }
        Ok(ok)
    }

    fn save(&self, item: &CacheItem) -> bool {
        let mut state = self.state();
        state.deferred.insert(item.get_key().to_vec(), item.clone());
        self.commit_locked(&mut state)
    }

    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.state()
            .deferred
            .insert(item.get_key().to_vec(), item.clone());
        true
    }

    fn commit(&self) -> bool {
        let mut state = self.state();
        self.commit_locked(&mut state)
    }
}

impl<B: Backend + 'static> crate::AdapterInterface for AbstractAdapter<B> {
    fn as_cache(
        &self,
    ) -> Option<&dyn symfony_cache_contracts::CacheInterface<Item = crate::CacheItem>> {
        Some(self)
    }

    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        self.clear_with_prefix(prefix)
    }

    fn debug_type(&self) -> String {
        B::CLASS.to_owned()
    }

    fn prune_pool(&self) -> Option<bool> {
        self.backend.prune_storage()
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
    ) -> Option<Result<Arc<dyn crate::AdapterInterface>, Throwable>> {
        Some(
            self.with_sub_namespace(namespace)
                .map(|pool| Arc::new(pool) as Arc<dyn crate::AdapterInterface>),
        )
    }
}

impl<B: Backend> CacheInterface for AbstractAdapter<B> {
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
            B::CLASS,
            &self.computing,
            logger.as_deref(),
            key,
            callback,
            beta,
            metadata,
            wrapper.as_ref().map(|wrapper| contracts_trait::Wrapping {
                wrapper,
                chain: None,
            }),
        )
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_item(key)
    }
}

impl<B: Backend> NamespacedPoolInterface for AbstractAdapter<B> {
    /// `withSubNamespace($namespace)`: a clone whose namespace has the
    /// sub-namespace added.
    fn with_sub_namespace(&self, namespace: &[u8]) -> Result<Self, Throwable> {
        CacheItem::validate_key_bytes(namespace)?;
        let mut state = self.state().clone();
        state.ids.clear();
        state.deferred.clear();
        let encoded = self.backend.encode_sub_namespace(namespace);
        state
            .namespace
            .extend_from_slice(encoded.as_deref().unwrap_or(namespace));
        state.namespace.push(B::NS_SEPARATOR);
        Ok(Self {
            backend: self.backend.duplicate(),
            state: Mutex::new(state),
            logger: Mutex::new(lock(&self.logger).clone()),
            computing: Mutex::new(lock(&self.computing).clone()),
            callback_wrapper: Mutex::new(lock(&self.callback_wrapper).clone()),
        })
    }
}

impl<B: Backend> ResettableInterface for AbstractAdapter<B> {
    fn reset(&self) {
        self.reset_with(false);
    }

    /// `reset($shutdown)`: commits the deferred items and forgets the
    /// namespace version. At a shutdown, it also closes the connections that
    /// the pool can open again.
    fn reset_with(&self, shutdown: bool) {
        if self.backend.reset_instead(shutdown) {
            return;
        }
        let mut state = self.state();
        if !state.deferred.is_empty() {
            self.commit_locked(&mut state);
        }
        state.namespace_version.clear();
        state.ids.clear();
        if shutdown {
            self.backend.close_on_shutdown();
        }
    }
}

impl<B: Backend + PruneableInterface> PruneableInterface for AbstractAdapter<B> {
    fn prune(&self) -> bool {
        self.backend.prune()
    }
}

/// A logger given as a PHP object (a container service): its
/// `log($level, $message, $context)`.
pub struct ObjectLogger(pub php2rs_compatibility_tools::value::value::Object);

impl LoggerInterface for ObjectLogger {
    fn log(&self, level: psr_log::LogLevel, message: &str, context: psr_log::Context) {
        let context: PhpArray = context
            .into_iter()
            .map(|(k, v)| {
                let value = match v {
                    psr_log::ContextValue::String(s) => Value::from(s),
                    psr_log::ContextValue::Value(v) => v,
                    psr_log::ContextValue::Exception(e) => Value::from(e.to_string()),
                };
                (Key::from(k.as_str()), value)
            })
            .collect();
        // a logger that throws is not the pool's failure
        let _ = self.0.call_method(
            "log",
            &[
                Value::from(level.to_string()),
                Value::from(message),
                Value::Array(context),
            ],
        );
    }
}

/// The methods [`call_object_method`] calls by name.
pub fn object_methods() -> Vec<String> {
    [
        "clear",
        "commit",
        "deleteItem",
        "deleteItems",
        "enableVersioning",
        "hasItem",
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

/// A cache error as a PHP throwable.
pub fn to_thrown(e: &Throwable) -> php2rs_compatibility_tools::value::value::Thrown {
    // what PHP code of an application threw stays as it is
    if let Some(thrown) = e.downcast_ref::<php2rs_compatibility_tools::value::value::Thrown>() {
        return thrown.clone();
    }
    let (class, message) = Exception::of(&**e).map_or_else(
        || ("Exception".to_owned(), e.to_string()),
        |e| (e.class().to_owned(), e.message.clone()),
    );
    php2rs_compatibility_tools::value::value::Thrown::new(class, message, 0)
}

/// `$adapter->$name(...$arguments)` on a pool that is a PHP object (a
/// container service): `clear()`, `prune()`, `reset()`, `commit()`,
/// `hasItem()`, `deleteItem()`, `deleteItems()`, `enableVersioning()`, the
/// methods of the cache contracts (see [`crate::object_methods`]),
/// `setCallbackWrapper()` (a [`CallbackWrapperObject`](crate::CallbackWrapperObject))
/// and `setLogger()` (a logger object); `None` for another method.
pub fn call_object_method<B: Backend + PruneableInterface + 'static>(
    adapter: &AbstractAdapter<B>,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
    if name.eq_ignore_ascii_case("prune") {
        return Some(Ok(Value::Bool(adapter.prune())));
    }
    call_unpruneable_object_method(adapter, name, arguments)
}

/// The methods [`call_unpruneable_object_method`] calls by name.
pub fn unpruneable_object_methods() -> Vec<String> {
    object_methods()
        .into_iter()
        .filter(|m| m != "prune")
        .collect()
}

/// [`call_object_method`] for a pool without `prune()`.
pub fn call_unpruneable_object_method<B: Backend + 'static>(
    adapter: &AbstractAdapter<B>,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
    use psr_cache::CacheItemPoolInterface as _;

    use crate::ResettableInterface as _;

    let string = |i: usize| -> Vec<u8> {
        arguments
            .get(i)
            .and_then(Value::to_php_string)
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
    };
    let thrown = |e: Throwable| to_thrown(&e);
    Some(match name.to_ascii_lowercase().as_str() {
        "clear" => Ok(Value::Bool(adapter.clear_with_prefix(&string(0)))),
        "commit" => Ok(Value::Bool(adapter.commit())),
        "setlogger" => {
            if let Some(Value::Object(logger)) = arguments.first() {
                adapter.set_logger(Arc::new(ObjectLogger(logger.clone())));
            }
            Ok(Value::Null)
        }
        "setcallbackwrapper" => {
            crate::contracts_trait::call_set_callback_wrapper(CLASS, arguments, |wrapper| {
                adapter.set_callback_wrapper(wrapper)
            })
        }
        "reset" => {
            adapter.reset_with(arguments.first().is_some_and(Value::is_truthy));
            Ok(Value::Null)
        }
        "enableversioning" => Ok(Value::Bool(
            adapter.enable_versioning(arguments.first().is_none_or(Value::is_truthy)),
        )),
        "hasitem" => adapter
            .has_item(&string(0))
            .map(Value::Bool)
            .map_err(thrown),
        "deleteitem" => adapter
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
            adapter.delete_items(&keys).map(Value::Bool).map_err(thrown)
        }
        _ => return crate::object_methods::call_contract_method(adapter, name, arguments),
    })
}

impl<B: Backend> Drop for AbstractAdapter<B> {
    /// `__destruct()`: commits the deferred items.
    fn drop(&mut self) {
        let mut state = lock(&self.state);
        if !state.deferred.is_empty() {
            self.commit_locked(&mut state);
        }
    }
}
