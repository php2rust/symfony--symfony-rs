//! Port of Symfony\Component\RateLimiter\Storage\InMemoryStorage.php.
//!
//! States are kept serialized, as upstream keeps them, and read back with
//! the classes of a [`StateClasses`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Storage/InMemoryStorage.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Object, PhpString, Value};

use crate::exception::Error;
use crate::limiter_interface::State;
use crate::php;
use crate::state_classes::StateClasses;
use crate::storage::storage_interface::StorageInterface;

/// States in memory, with their expiry instants.
#[derive(Debug, Default)]
pub struct InMemoryStorage {
    buckets: Mutex<HashMap<String, (Option<f64>, PhpString)>>,
    classes: StateClasses,
}

impl InMemoryStorage {
    pub fn new() -> Self {
        Self::default()
    }

    /// A storage that also reads back the classes `classes` lists.
    pub fn with_classes(classes: StateClasses) -> Self {
        Self {
            buckets: Mutex::default(),
            classes,
        }
    }

    fn get_expire_at(
        buckets: &HashMap<String, (Option<f64>, PhpString)>,
        limiter_state: &State,
    ) -> Option<f64> {
        if let Some(expire_seconds) = limiter_state.get_expiration_time() {
            return Some(php::microtime() + php::float(expire_seconds));
        }

        buckets
            .get(&limiter_state.get_id())
            .and_then(|(expire_at, _)| *expire_at)
    }
}

impl StorageInterface for InMemoryStorage {
    fn save(&self, limiter_state: &State) -> Result<(), Error> {
        let mut buckets = self.buckets.lock().unwrap_or_else(PoisonError::into_inner);
        let expire_at = Self::get_expire_at(&buckets, limiter_state);
        let object: Object = Arc::clone(limiter_state) as Object;
        buckets.insert(
            limiter_state.get_id(),
            (expire_at, serialize(&Value::Object(object))),
        );
        Ok(())
    }

    fn fetch(&self, limiter_state_id: &str) -> Result<Option<State>, Error> {
        let mut buckets = self.buckets.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((expire_at, limiter_state)) = buckets.get(limiter_state_id) else {
            return Ok(None);
        };
        if expire_at.is_some_and(|expire_at| expire_at <= php::microtime()) {
            buckets.remove(limiter_state_id);

            return Ok(None);
        }

        Ok(self.classes.unserialize(limiter_state.as_bytes()))
    }

    fn delete(&self, limiter_state_id: &str) -> Result<(), Error> {
        self.buckets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(limiter_state_id);
        Ok(())
    }
}
