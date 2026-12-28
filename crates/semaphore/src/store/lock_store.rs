//! `LockStore`: a semaphore made of the locks of a symfony/lock
//! `LockFactory`, one lock per slot (`<resource>_<index>`, `limit` of
//! them), `weight` of them held by a key (feature `lock`).
//!
//! The key's state holds its locks, as upstream's array of `Lock`
//! objects; [`LockStore::existing_locks`] gives them back.
//!
//! Upstream: symfony/semaphore Store/LockStore.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_lock::{Lock, LockFactory, LockInterface as _};

use crate::exception::{Exception, Result};
use crate::key::Key;
use crate::persisting_store_interface::PersistingStoreInterface;
use crate::php;

/// `LockStore::class`, also the key state that holds the locks.
pub const CLASS: &str = "Symfony\\Component\\Semaphore\\Store\\LockStore";

/// `LockStore`.
#[derive(Debug)]
pub struct LockStore {
    lock_factory: LockFactory,
}

/// A `Lock` in the key's state.
#[derive(Debug)]
struct LockObject(Arc<Lock>);

impl PhpObject for LockObject {
    fn class(&self) -> &str {
        symfony_lock::lock::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl LockStore {
    /// `new LockStore($lockFactory)`.
    pub fn new(lock_factory: LockFactory) -> Self {
        Self { lock_factory }
    }

    /// `getExistingLocks($key)`: the locks the key holds in its state.
    pub fn existing_locks(key: &Key) -> Vec<Arc<Lock>> {
        let Some(Value::Array(locks)) = key.get_state(CLASS) else {
            return Vec::new();
        };
        locks
            .iter()
            .filter_map(|(_, lock)| {
                let Value::Object(object) = lock else {
                    return None;
                };
                let any: Arc<dyn std::any::Any + Send + Sync> = Arc::<dyn PhpObject>::clone(object);
                any.downcast::<LockObject>()
                    .ok()
                    .map(|lock| Arc::clone(&lock.0))
            })
            .collect()
    }

    /// `$key->setState(LockStore::class, $locks)`.
    fn set_locks(key: &Key, locks: &[Arc<Lock>]) {
        let array = PhpArray::list(
            locks
                .iter()
                .map(|lock| Value::new_object(LockObject(Arc::clone(lock)))),
        );
        key.set_state(CLASS, Value::Array(array));
    }

    /// `releaseLocks($locks, $key)`: releases every lock, then forgets
    /// them; the first `LockReleasingException` becomes a
    /// `SemaphoreReleasingException`.
    fn release_locks(locks: &[Arc<Lock>], key: &Key) -> Result<()> {
        let mut lock_releasing_exception: Option<symfony_lock::Exception> = None;
        for lock in locks {
            match lock.release() {
                Ok(()) => {}
                Err(e) if e.is_releasing() => {
                    lock_releasing_exception.get_or_insert(e);
                }
                Err(e) => return Err(Exception::from(&e)),
            }
        }
        key.remove_state(CLASS);
        if let Some(e) = lock_releasing_exception {
            return Err(Exception::releasing(key, e.message()));
        }
        Ok(())
    }

    /// `createLocks($key, $ttlInSecond)`: `weight` free slots, from a
    /// random start point.
    fn create_locks(&self, key: &Key, ttl_in_second: f64) -> Result<Vec<Arc<Lock>>> {
        let mut locks: Vec<Arc<Lock>> = Vec::new();
        let lock_name = key.resource();
        let limit = key.get_limit();
        let weight = usize::try_from(key.get_weight()).unwrap_or(usize::MAX);

        // A random start point gives a higher chance to catch a free slot
        // directly.
        let slots = u64::try_from(limit).unwrap_or(1);
        let start_point = php::random_int(0, slots - 1);

        let mut previous_exception: Option<Exception> = None;
        for i in 0..slots {
            let index = (start_point + i) % slots;
            let lock = self.lock_factory.create_lock(
                &format!("{lock_name}_{index}"),
                Some(ttl_in_second),
                false,
            );
            match lock.acquire(false) {
                Ok(true) => {
                    locks.push(Arc::new(lock));
                    if locks.len() >= weight {
                        break;
                    }
                    continue;
                }
                Ok(false) => {}
                Err(e) if e.is_exception() => {
                    previous_exception = Some(Exception::from(&e));
                    break;
                }
                Err(e) => return Err(Exception::from(&e)),
            }
            // No chance left to get enough locks.
            if locks.len() as u64 + slots - i < weight as u64 {
                break;
            }
        }

        if locks.len() == weight {
            return Ok(locks);
        }

        // Release the locks already acquired; a releasing exception is
        // dropped, as the acquiring exception is thrown in the end.
        match Self::release_locks(&locks, key) {
            Err(e) if e.class() != &crate::exception::ExceptionClass::SemaphoreReleasing => {
                return Err(e);
            }
            _ => {}
        }

        Err(previous_exception
            .unwrap_or_else(|| Exception::acquiring(key, "There were no free locks found")))
    }
}

impl PersistingStoreInterface for LockStore {
    fn save(&self, key: &Key, ttl_in_second: f64) -> Result<()> {
        if self.exists(key)? {
            return self.put_off_expiration(key, ttl_in_second);
        }
        let locks = self.create_locks(key, ttl_in_second)?;
        Self::set_locks(key, &locks);
        key.mark_unserializable(Some(CLASS));
        Ok(())
    }

    fn delete(&self, key: &Key) -> Result<()> {
        Self::release_locks(&Self::existing_locks(key), key)
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        let locks = Self::existing_locks(key);
        let mut acquired = Vec::new();
        for lock in &locks {
            if !lock.is_expired() && lock.is_acquired().map_err(|e| Exception::from(&e))? {
                acquired.push(Arc::clone(lock));
            }
        }
        if (acquired.len() as u64) < u64::try_from(key.get_weight()).unwrap_or(0) {
            Self::release_locks(&locks, key)?;
            return Ok(false);
        }
        Self::set_locks(key, &acquired);
        Ok(true)
    }

    fn put_off_expiration(&self, key: &Key, ttl_in_second: f64) -> Result<()> {
        let locks = Self::existing_locks(key);
        if locks.len() as u64 != u64::try_from(key.get_weight()).unwrap_or(0) {
            Self::release_locks(&locks, key)?;
            return Err(Exception::expired(
                key,
                "One or multiple locks were not even acquired.",
                None,
            ));
        }
        for lock in &locks {
            if let Err(e) = lock.refresh(Some(ttl_in_second)) {
                Self::release_locks(&locks, key)?;
                return Err(Exception::expired(
                    key,
                    &format!("Failed to refresh one or multiple locks: {}", e.message()),
                    Some(Exception::from(&e)),
                ));
            }
            if lock.is_expired() {
                Self::release_locks(&locks, key)?;
                return Err(Exception::expired(
                    key,
                    "Failed to refresh one or multiple locks.",
                    None,
                ));
            }
        }
        Ok(())
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}
