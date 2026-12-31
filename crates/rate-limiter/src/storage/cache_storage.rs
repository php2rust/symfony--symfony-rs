//! Port of Symfony\Component\RateLimiter\Storage\CacheStorage.php.
//!
//! The pool holds the state object as its value; a state read back is
//! one of the classes of a [`StateClasses`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/rate-limiter Storage/CacheStorage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::declare_class;
use php2rs_compatibility_tools::value::{Object, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};

use crate::exception::Error;
use crate::limiter_interface::State;
use crate::php;
use crate::state_classes::StateClasses;
use crate::storage::storage_interface::StorageInterface;

/// States in a PSR-6 pool, under the SHA-1 of their ids.
#[derive(Debug)]
pub struct CacheStorage<P> {
    pool: P,
    classes: StateClasses,
}

impl<P: CacheItemPoolInterface> CacheStorage<P> {
    pub fn new(pool: P) -> Self {
        Self::with_classes(pool, StateClasses::new())
    }

    /// A storage that also reads back the classes `classes` lists. The
    /// marshaller of the pool must find them, as PHP's autoloader does: else
    /// each hit would begin a new window, and nothing would be refused.
    pub fn with_classes(pool: P, classes: StateClasses) -> Self {
        for (class, constructor) in classes.constructors() {
            let constructor = Arc::clone(constructor);
            declare_class(class, Arc::new(move |data| Ok(constructor(data))));
        }
        Self { pool, classes }
    }
}

impl<P: CacheItemPoolInterface> StorageInterface for CacheStorage<P> {
    fn save(&self, limiter_state: &State) -> Result<(), Error> {
        let mut cache_item = self
            .pool
            .get_item(php::sha1(&limiter_state.get_id()).as_bytes())
            .map_err(Error::Cache)?;
        cache_item.set(Value::Object(Arc::clone(limiter_state) as Object));
        if let Some(expire_after) = limiter_state.get_expiration_time() {
            cache_item.expires_after(Some(Ttl::Seconds(expire_after)));
        }

        self.pool.save(&cache_item);
        Ok(())
    }

    fn fetch(&self, limiter_state_id: &str) -> Result<Option<State>, Error> {
        let cache_item = self
            .pool
            .get_item(php::sha1(limiter_state_id).as_bytes())
            .map_err(Error::Cache)?;

        Ok(self.classes.state_of(&cache_item.get()))
    }

    fn delete(&self, limiter_state_id: &str) -> Result<(), Error> {
        self.pool
            .delete_item(php::sha1(limiter_state_id).as_bytes())
            .map_err(Error::Cache)?;
        Ok(())
    }
}
