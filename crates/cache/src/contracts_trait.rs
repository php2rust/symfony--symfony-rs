//! Port of Symfony\Component\Cache\Traits\ContractsTrait.php: `get()` for
//! the pools that use the trait ([`AbstractAdapter`](crate::AbstractAdapter)
//! and [`TagAwareAdapter`](crate::TagAwareAdapter)). A recursive `get()` of
//! a key being computed is neither wrapped nor saved; a computed item that
//! expires gets its expiry and computation time as metadata. The callback
//! is called directly, as upstream does on the command line, where no
//! `LockRegistry` wraps it, unless the pool was given a [`CallbackWrapper`]
//! (`setCallbackWrapper()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/ContractsTrait.php

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{Key, PhpArray, Value};
use psr_cache::{CacheItemPoolInterface, Throwable};
use psr_log::LoggerInterface;
use symfony_cache_contracts::{Callback, METADATA_CTIME, METADATA_EXPIRY, METADATA_TAGS};

use crate::cache_item::{CacheItem, microtime};
use crate::exception::Exception;

/// `setCallbackWrapper($callbackWrapper)`'s callable: called in place of
/// the callback of `get()` with the callback, the item and the `save`
/// flag. Upstream also passes the pool, `$setMetadata`, the logger and
/// `$beta`, which only `LockRegistry::compute()` reads; it is not ported
/// (the command line does not use it).
pub type CallbackWrapper = Arc<
    dyn Fn(&mut Callback<'_, CacheItem>, &mut CacheItem, &mut bool) -> Result<Value, Throwable>
        + Send
        + Sync,
>;

/// What `$setMetadata` did to `$metadata`.
pub(crate) enum MetadataChange {
    Set { expiry: f64, ctime: i64 },
    Unset,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$setMetadata($item, $startTime, $metadata)`.
pub(crate) fn set_metadata(item: &mut CacheItem, start_time: f64) -> MetadataChange {
    let end_time = microtime();
    match item.expiry {
        Some(expiry) if expiry > end_time => {
            #[expect(clippy::cast_possible_truncation, reason = "PHP's (int) ceil()")]
            let ctime = (1000.0 * (end_time - start_time)).ceil() as i64;
            item.new_metadata
                .insert(METADATA_EXPIRY, Value::Float(expiry));
            item.new_metadata.insert(METADATA_CTIME, Value::Int(ctime));
            MetadataChange::Set { expiry, ctime }
        }
        _ => MetadataChange::Unset,
    }
}

/// `ContractsTrait::doGet($pool, $key, $callback, $beta, &$metadata)`.
/// `class` is `static::class`, `computing` is `$this->computing`,
/// `callback_wrapper` is `$this->callbackWrapper` (`None`: the callback is called
/// directly).
#[expect(
    clippy::too_many_arguments,
    reason = "the pool's state that the trait reads, then get()'s arguments"
)]
pub(crate) fn do_get<P>(
    pool: &P,
    class: &str,
    computing: &Mutex<HashSet<Vec<u8>>>,
    logger: Option<&dyn LoggerInterface>,
    key: &[u8],
    callback: &mut Callback<'_, CacheItem>,
    beta: Option<f64>,
    metadata: &mut PhpArray,
    callback_wrapper: Option<&CallbackWrapper>,
) -> Result<Value, Throwable>
where
    P: CacheItemPoolInterface<Item = CacheItem> + ?Sized,
{
    let beta = beta.unwrap_or(1.0);
    if 0.0 > beta {
        return Err(Exception::invalid_argument(
            symfony_cache_contracts::invalid_beta_message(class, beta),
        ));
    }
    let mut change = None;
    let mut wrapped = |item: &mut CacheItem, save: &mut bool| -> Result<Value, Throwable> {
        // don't wrap nor save recursive calls
        if lock(computing).contains(key) {
            let value = callback(item, save)?;
            *save = false;
            return Ok(value);
        }
        lock(computing).insert(key.to_vec());
        let start_time = microtime();
        let result = match callback_wrapper {
            Some(callback_wrapper) => callback_wrapper(callback, item, save),
            None => callback(item, save),
        };
        lock(computing).remove(key);
        let value = result?;
        change = Some(set_metadata(item, start_time));
        Ok(value)
    };
    let value = symfony_cache_contracts::do_get(
        pool,
        class,
        key,
        &mut wrapped,
        Some(beta),
        metadata,
        logger,
    )?;
    match change {
        Some(MetadataChange::Set { expiry, ctime }) => {
            metadata.insert(METADATA_EXPIRY, Value::Float(expiry));
            metadata.insert(METADATA_CTIME, Value::Int(ctime));
        }
        Some(MetadataChange::Unset) => {
            for name in [METADATA_EXPIRY, METADATA_CTIME, METADATA_TAGS] {
                metadata.remove(&Key::from(name));
            }
        }
        None => {}
    }
    Ok(value)
}
