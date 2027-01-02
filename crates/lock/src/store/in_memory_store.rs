//! `InMemoryStore`: locks in this store instance only (read locks too).
//!
//! Upstream: symfony/lock Store/InMemoryStore.php

use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Exception, Result};
use crate::key::Key;
use crate::persisting_store_interface::{PersistingStoreInterface, SharedLockStoreInterface};
use crate::php;

/// `InMemoryStore::class`, also the key state that holds the token.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\InMemoryStore";

/// `InMemoryStore`.
#[derive(Debug, Default)]
pub struct InMemoryStore {
    locks: Mutex<Locks>,
}

#[derive(Debug, Default)]
struct Locks {
    /// Write locks: resource => token.
    locks: HashMap<String, String>,
    /// Read locks: resource => tokens.
    read_locks: HashMap<String, BTreeSet<String>>,
}

impl InMemoryStore {
    /// `new InMemoryStore()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `$store == new InMemoryStore()`: whether no key holds a lock here.
    pub fn is_empty(&self) -> bool {
        let locks = self.locks();
        locks.locks.is_empty() && locks.read_locks.is_empty()
    }

    fn locks(&self) -> MutexGuard<'_, Locks> {
        self.locks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// `getUniqueToken($key)`: the key's token, made on first use.
fn unique_token(key: &Key) -> String {
    if !key.has_state(CLASS) {
        let token = php::base64_encode(&php::random_bytes(32));
        key.set_state(CLASS, Value::from(token));
    }
    match key.get_state(CLASS) {
        Some(Value::String(token)) => token.to_string_lossy().into_owned(),
        Some(other) => other
            .to_php_string()
            .map_or_else(String::new, |token| token.to_string_lossy().into_owned()),
        None => String::new(),
    }
}

impl PersistingStoreInterface for InMemoryStore {
    fn save(&self, key: &Key) -> Result<()> {
        let hash_key = key.resource().to_owned();
        let token = unique_token(key);
        let mut locks = self.locks();
        if let Some(owner) = locks.locks.get(&hash_key) {
            // Already acquired.
            if *owner == token {
                return Ok(());
            }
            return Err(Exception::conflicted());
        }
        // Check for promotion.
        if let Some(readers) = locks.read_locks.get(&hash_key)
            && readers.contains(&token)
            && readers.len() == 1
        {
            locks.read_locks.remove(&hash_key);
            locks.locks.insert(hash_key, token);
            return Ok(());
        }
        if locks
            .read_locks
            .get(&hash_key)
            .is_some_and(|readers| !readers.is_empty())
        {
            return Err(Exception::conflicted());
        }
        locks.locks.insert(hash_key, token);
        Ok(())
    }

    fn delete(&self, key: &Key) -> Result<()> {
        if !key.has_state(CLASS) {
            return Ok(());
        }

        let hash_key = key.resource();
        let token = unique_token(key);
        let mut locks = self.locks();
        if let Some(readers) = locks.read_locks.get_mut(hash_key) {
            readers.remove(&token);
            if readers.is_empty() {
                locks.read_locks.remove(hash_key);
            }
        }
        if locks.locks.get(hash_key) == Some(&token) {
            locks.locks.remove(hash_key);
        }
        Ok(())
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        if !key.has_state(CLASS) {
            return Ok(false);
        }

        let hash_key = key.resource();
        let token = unique_token(key);
        let locks = self.locks();
        Ok(locks
            .read_locks
            .get(hash_key)
            .is_some_and(|readers| readers.contains(&token))
            || locks.locks.get(hash_key) == Some(&token))
    }

    fn put_off_expiration(&self, key: &Key, _ttl: f64) -> Result<()> {
        if !self.exists(key)? {
            return Err(Exception::conflicted());
        }
        Ok(())
    }

    fn as_shared(&self) -> Option<&dyn SharedLockStoreInterface> {
        Some(self)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}

impl SharedLockStoreInterface for InMemoryStore {
    fn save_read(&self, key: &Key) -> Result<()> {
        let hash_key = key.resource().to_owned();
        let token = unique_token(key);
        let mut locks = self.locks();
        // Check whether the lock is already acquired in read mode.
        if let Some(readers) = locks.read_locks.get_mut(&hash_key) {
            readers.insert(token);
            return Ok(());
        }
        // Check for demotion.
        if let Some(owner) = locks.locks.get(&hash_key) {
            if *owner != token {
                return Err(Exception::conflicted());
            }
            locks.locks.remove(&hash_key);
        }
        locks.read_locks.entry(hash_key).or_default().insert(token);
        Ok(())
    }
}
