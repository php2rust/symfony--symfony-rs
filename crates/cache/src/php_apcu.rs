//! The functions of PHP's `APCu` extension (5.1, `apc.serializer=php`,
//! `apc.use_request_time=0`) that `ApcuAdapter` calls, as an in-process
//! store: the entries live as long as the process, as `APCu`'s shared
//! memory lives as long as the PHP process (or the FPM pool) that made it.
//! Every thread of the process sees the same entries.
//!
//! Values are kept serialized, as `APCu`'s `php` serializer keeps them: a
//! fetch gives a copy, and storing a value that `serialize()` refuses
//! throws its `Exception` after the other entries of the call are stored.
//! An entry with a time to live expires that many seconds after it was
//! stored, by the wall clock.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::serialize::serialize;
use psr_cache::Throwable;

use crate::marshaller::{self, DefaultMarshaller, MarshallerInterface, PhpException};

struct Entry {
    /// `serialize()` of the value.
    data: Vec<u8>,
    /// When the entry expires (seconds since the epoch), if it does.
    expires: Option<f64>,
}

static STORE: Mutex<Option<HashMap<Vec<u8>, Entry>>> = Mutex::new(None);

fn store() -> MutexGuard<'static, Option<HashMap<Vec<u8>, Entry>>> {
    STORE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with_store<T>(f: impl FnOnce(&mut HashMap<Vec<u8>, Entry>) -> T) -> T {
    let mut store = store();
    let store = store.get_or_insert_with(HashMap::new);
    let now = now();
    store.retain(|_, entry| entry.expires.is_none_or(|expires| now < expires));
    f(store)
}

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

fn entry(value: &Value, ttl: i64) -> Result<Entry, String> {
    if let Some(message) = marshaller::not_serializable(value) {
        return Err(message);
    }
    #[expect(clippy::cast_precision_loss, reason = "a time to live in seconds")]
    let expires = (ttl > 0).then(|| now() + ttl as f64);
    Ok(Entry {
        data: serialize(value).as_bytes().to_vec(),
        expires,
    })
}

/// `apcu_fetch($keys, $success)`: the values of the keys that exist.
///
/// # Errors
///
/// What `unserialize()` throws for a stored value.
pub fn fetch(keys: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Value)>, Throwable> {
    let found: Vec<(Vec<u8>, Vec<u8>)> = with_store(|store| {
        keys.iter()
            .filter_map(|key| store.get(key).map(|e| (key.clone(), e.data.clone())))
            .collect()
    });
    let unserializer = DefaultMarshaller::default();
    found
        .into_iter()
        .map(|(key, data)| Ok((key, unserializer.unmarshall(&data)?)))
        .collect()
}

/// `apcu_exists($key)`.
pub fn exists(key: &[u8]) -> bool {
    with_store(|store| store.contains_key(key))
}

/// `apcu_store($values, null, $ttl)`: the keys that were not stored.
///
/// # Errors
///
/// `serialize()`'s `Exception` for the first value it refuses; the other
/// values are stored.
pub fn store_values(values: &[(Vec<u8>, Value)], ttl: i64) -> Result<Vec<Vec<u8>>, Throwable> {
    let mut error = None;
    with_store(|store| {
        for (key, value) in values {
            match entry(value, ttl) {
                Ok(entry) => {
                    store.insert(key.clone(), entry);
                }
                Err(message) => {
                    error.get_or_insert(message);
                }
            }
        }
    });
    match error {
        Some(message) => Err(PhpException::thrown("Exception", message)),
        None => Ok(Vec::new()),
    }
}

/// `apcu_add($key, $value)`: `false` when the key exists.
///
/// # Errors
///
/// `serialize()`'s `Exception` for a value it refuses.
pub fn add(key: &[u8], value: &Value) -> Result<bool, Throwable> {
    let entry = entry(value, 0).map_err(|message| PhpException::thrown("Exception", message))?;
    Ok(with_store(|store| {
        if store.contains_key(key) {
            return false;
        }
        store.insert(key.to_vec(), entry);
        true
    }))
}

/// `apcu_delete($key)`.
pub fn delete(key: &[u8]) -> bool {
    with_store(|store| store.remove(key).is_some())
}

/// `apcu_delete(new APCUIterator('/^'.preg_quote($prefix, '/').'/',
/// APC_ITER_KEY))`: deletes the keys that start with the prefix.
pub fn delete_prefixed(prefix: &[u8]) -> bool {
    with_store(|store| store.retain(|key, _| !key.starts_with(prefix)));
    true
}

/// `apcu_clear_cache()`.
pub fn clear_cache() -> bool {
    with_store(HashMap::clear);
    true
}
