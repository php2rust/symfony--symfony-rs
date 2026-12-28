//! Port of Symfony\Component\Security\Core\Signature\ExpiredSignatureStorage.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Signature/ExpiredSignatureStorage.php

use php2rs_compatibility_tools::value::Value;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};

use crate::exception::Error;
use crate::util::cache_error;

/// The pool's steps the storage takes, over any PSR-6 pool.
trait UsageCache: Send + Sync {
    /// `hasItem($key) ? getItem($key)->get() : 0`.
    fn count(&self, key: &[u8]) -> Result<Value, Error>;

    /// Reads the item's value, gives it to `next`, and saves what it
    /// returns for `lifetime` seconds.
    fn update(
        &self,
        key: &[u8],
        lifetime: i64,
        next: &mut dyn FnMut(Value) -> Result<Value, Error>,
    ) -> Result<(), Error>;
}

impl<P: CacheItemPoolInterface> UsageCache for P {
    fn count(&self, key: &[u8]) -> Result<Value, Error> {
        if !self.has_item(key).map_err(cache_error)? {
            return Ok(Value::Int(0));
        }
        Ok(self.get_item(key).map_err(cache_error)?.get())
    }

    fn update(
        &self,
        key: &[u8],
        lifetime: i64,
        next: &mut dyn FnMut(Value) -> Result<Value, Error>,
    ) -> Result<(), Error> {
        let mut item = self.get_item(key).map_err(cache_error)?;
        let value = next(item.get())?;

        // a fetched item does not carry its expiration, it has to be set on
        // every save
        item.set(value);
        item.expires_after(Some(Ttl::Seconds(lifetime)));
        self.save(&item);
        Ok(())
    }
}

/// `final class ExpiredSignatureStorage`: counts how often each hash was
/// used.
pub struct ExpiredSignatureStorage {
    cache: Box<dyn UsageCache>,
    lifetime: i64,
}

impl std::fmt::Debug for ExpiredSignatureStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExpiredSignatureStorage")
            .field("lifetime", &self.lifetime)
            .finish_non_exhaustive()
    }
}

impl ExpiredSignatureStorage {
    /// `new ExpiredSignatureStorage($cache, $lifetime)`.
    pub fn new<P: CacheItemPoolInterface + 'static>(cache: P, lifetime: i64) -> Self {
        Self {
            cache: Box::new(cache),
            lifetime,
        }
    }

    /// `countUsages($hash)`.
    ///
    /// # Errors
    ///
    /// What the pool throws, and the `TypeError` of a stored value that is
    /// not an integer.
    pub fn count_usages(&self, hash: &str) -> Result<i64, Error> {
        int_value(self.cache.count(&key(hash))?)
    }

    /// `incrementUsages($hash, $lifetime)`: the number of usages once this
    /// one is accounted for. `lifetime` is the number of seconds to keep
    /// the counter for, when longer than the configured lifetime.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    pub fn increment_usages(&self, hash: &str, lifetime: Option<i64>) -> Result<i64, Error> {
        let mut usages = 0;
        let lifetime = self.lifetime.max(lifetime.unwrap_or(0));
        self.cache.update(&key(hash), lifetime, &mut |stored| {
            // `($item->get() ?? 0) + 1`
            let stored = if stored.is_null() {
                Value::Int(0)
            } else {
                stored
            };
            let sum = php2rs_compatibility_tools::value::ops::add(&stored, &Value::Int(1))
                .map_err(Error::thrown)?;
            usages = int_value(sum.clone())?;
            Ok(sum)
        })?;
        Ok(usages)
    }
}

/// `rawurlencode($hash)`.
fn key(hash: &str) -> Vec<u8> {
    php2rs_compatibility_tools::value::url::rawurlencode(hash.as_bytes())
}

/// The `int` return type: an integer, or a `TypeError`.
fn int_value(value: Value) -> Result<i64, Error> {
    match value {
        Value::Int(n) => Ok(n),
        other => Err(Error::php(
            "TypeError",
            format!(
                "Symfony\\Component\\Security\\Core\\Signature\\ExpiredSignatureStorage::countUsages(): Return value must be of type int, {} returned",
                other.debug_type()
            ),
        )),
    }
}
