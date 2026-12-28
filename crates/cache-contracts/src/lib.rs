//! Port of symfony/cache-contracts: `ItemInterface` (PSR-6 items with tags
//! and metadata), `CacheInterface` (`get()` with a callback computing a
//! missing value, `delete()`), `CallbackInterface`, `TagAwareCacheInterface`,
//! `NamespacedPoolInterface`, and `CacheTrait`'s `get()` for any PSR-6 pool,
//! with probabilistic early expiration.
//!
//! Keys are PHP strings (bytes), values php-value [`Value`]s, errors psr-cache
//! [`Throwable`]s. A callback is a Rust closure taking the item and the
//! `$save` flag (`CallbackInterface::__invoke()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache-contracts ItemInterface.php CacheInterface.php CallbackInterface.php TagAwareCacheInterface.php NamespacedPoolInterface.php CacheTrait.php

#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, ops};
pub use psr_cache::Throwable;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use psr_log::{LoggerInterface, context};

/// `Symfony\Contracts\Cache\ItemInterface`.
pub const ITEM_INTERFACE: &str = "Symfony\\Contracts\\Cache\\ItemInterface";
/// `Symfony\Contracts\Cache\CacheInterface`.
pub const CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\CacheInterface";
/// `Symfony\Contracts\Cache\CallbackInterface`.
pub const CALLBACK_INTERFACE: &str = "Symfony\\Contracts\\Cache\\CallbackInterface";
/// `Symfony\Contracts\Cache\TagAwareCacheInterface`.
pub const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";
/// `Symfony\Contracts\Cache\NamespacedPoolInterface`.
pub const NAMESPACED_POOL_INTERFACE: &str = "Symfony\\Contracts\\Cache\\NamespacedPoolInterface";

/// `ItemInterface::METADATA_EXPIRY`: the Unix timestamp the item expires
/// at.
pub const METADATA_EXPIRY: &str = "expiry";
/// `ItemInterface::METADATA_CTIME`: the time the item took to be created,
/// in milliseconds.
pub const METADATA_CTIME: &str = "ctime";
/// `ItemInterface::METADATA_TAGS`: the item's tags, as `string[]`.
pub const METADATA_TAGS: &str = "tags";
/// `ItemInterface::METADATA_SAVE_FAILED`: the failure to save the value
/// computed by [`CacheInterface::get`]. Set to `true` in the `metadata`
/// argument of `get()` only, never in [`ItemInterface::get_metadata`].
pub const METADATA_SAVE_FAILED: &str = "save_failed";
/// `ItemInterface::RESERVED_CHARACTERS`: characters a key or tag cannot
/// hold.
pub const RESERVED_CHARACTERS: &str = "{}()/\\@:";

/// `ItemInterface`: a PSR-6 item with tags and metadata.
pub trait ItemInterface: CacheItemInterface {
    /// `tag($tags)`: adds a tag (a string or `\Stringable`) or an array of
    /// tags. Errs with an `InvalidArgumentException` for an invalid tag,
    /// or a `CacheException` when the item comes from a pool that is not
    /// tag-aware.
    fn tag(&mut self, tags: &Value) -> Result<&mut Self, Throwable>;

    /// `getMetadata()`: the metadata saved with the value; see the
    /// `METADATA_*` keys.
    fn get_metadata(&self) -> PhpArray;
}

/// `CallbackInterface::__invoke($item, &$save)`: computes the value of a
/// missing item; setting `save` to `false` keeps it out of the pool.
pub type Callback<'a, I> = dyn FnMut(&mut I, &mut bool) -> Result<Value, Throwable> + 'a;

/// `CacheInterface`: fetching a value or computing it on a miss.
pub trait CacheInterface: Send + Sync {
    /// The items the callback is given.
    type Item: CacheItemInterface;

    /// `get($key, $callback, $beta, &$metadata)`: the cached value, or the
    /// value `callback` computes on a miss (saved unless it clears its
    /// `save` flag). `beta` controls early expiration: `0` disables it,
    /// `INF` forces a recomputation, `None` is the pool's default
    /// (usually `1.0`). `metadata` receives the item's metadata, plus
    /// [`METADATA_SAVE_FAILED`] when the computed value could not be
    /// saved. Errs
    /// with an `InvalidArgumentException` for an invalid key or a
    /// negative `beta`.
    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, Self::Item>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable>;

    /// `delete($key)`: removes the item; `true` on success. Errs with an
    /// `InvalidArgumentException` for an invalid key.
    fn delete(&self, key: &[u8]) -> Result<bool, Throwable>;
}

/// `TagAwareCacheInterface`: invalidating items by tag.
pub trait TagAwareCacheInterface: CacheInterface {
    /// `invalidateTags($tags)`: invalidates every item with one of the
    /// tags; `true` on success. Errs with an `InvalidArgumentException`
    /// for an invalid tag.
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable>;
}

/// `NamespacedPoolInterface`: pools that prefix keys with a namespace.
pub trait NamespacedPoolInterface {
    /// `withSubNamespace($namespace)`: a new pool for the sub-namespace;
    /// this pool is not changed. Errs with an `InvalidArgumentException`
    /// when the namespace holds a reserved character.
    fn with_sub_namespace(&self, namespace: &[u8]) -> Result<Self, Throwable>
    where
        Self: Sized;
}

/// The `InvalidArgumentException` `CacheTrait` throws for a negative
/// `$beta`: an anonymous class extending `\InvalidArgumentException` and
/// implementing `Psr\Cache\InvalidArgumentException`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidBeta(pub String);

impl fmt::Display for InvalidBeta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for InvalidBeta {}

/// The message for a negative `$beta` given to `<class>::get()`, PHP's
/// `sprintf('... %f given.')` (six decimals).
pub fn invalid_beta_message(class: &str, beta: f64) -> String {
    format!(
        "Argument \"$beta\" provided to \"{class}::get()\" must be a positive number, {} given.",
        php_f(beta)
    )
}

/// `sprintf('%f', $x)`: six decimals; PHP writes infinities as `inf`/`-inf`
/// and NaN as `nan`.
fn php_f(x: f64) -> String {
    if x.is_nan() {
        "nan".to_owned()
    } else if x.is_infinite() {
        if x > 0.0 { "inf" } else { "-inf" }.to_owned()
    } else {
        format!("{x:.6}")
    }
}

/// `CacheTrait::doGet($pool, $key, $callback, $beta, &$metadata, $logger)`:
/// `get()` for a PSR-6 pool. `class` is `static::class`, for the message
/// of a negative `beta`. A hit is recomputed early with a probability that
/// grows as its expiry nears (by the item's `ctime` metadata and `beta`).
pub fn do_get<P>(
    pool: &P,
    class: &str,
    key: &[u8],
    callback: &mut Callback<'_, P::Item>,
    beta: Option<f64>,
    metadata: &mut PhpArray,
    logger: Option<&dyn LoggerInterface>,
) -> Result<Value, Throwable>
where
    P: CacheItemPoolInterface + ?Sized,
    P::Item: ItemInterface,
{
    let beta = beta.unwrap_or(1.0);
    if 0.0 > beta {
        return Err(Throwable::from(
            Box::new(InvalidBeta(invalid_beta_message(class, beta)))
                as Box<dyn Error + Send + Sync>,
        ));
    }
    let mut item = pool.get_item(key)?;
    *metadata = item.get_metadata();
    if !item.is_hit()
        || f64::INFINITY == beta
        || !metadata.is_empty() && elect_early_recomputation(&mut item, metadata, beta, logger)?
    {
        let mut save = true;
        let value = callback(&mut item, &mut save)?;
        item.set(value);
        if save && !pool.save(&item) {
            metadata.insert(METADATA_SAVE_FAILED, Value::Bool(true));
        }
    }
    Ok(item.get())
}

/// `electEarlyRecomputation()`: tells whether a hit should be recomputed
/// before it expires, to prevent cache stampedes.
fn elect_early_recomputation<I: CacheItemInterface>(
    item: &mut I,
    metadata: &PhpArray,
    beta: f64,
    logger: Option<&dyn LoggerInterface>,
) -> Result<bool, Throwable> {
    let get = |key: &str| {
        metadata
            .get(&Key::from(key))
            .filter(|value| value.is_truthy())
            .map(ops::to_float)
    };
    let (Some(expiry), Some(ctime)) = (get(METADATA_EXPIRY), get(METADATA_CTIME)) else {
        return Ok(false);
    };
    let now = microtime();
    #[expect(clippy::cast_precision_loss, reason = "PHP divides two ints as floats")]
    let random = random_int()? as f64 / i64::MAX as f64;
    if expiry > now - ctime / 1000.0 * beta * random.ln() {
        return Ok(false);
    }

    // force applying defaultLifetime to expiry
    item.expires_at(None);
    if let Some(logger) = logger {
        logger.info(
            "Item \"{key}\" elected for early recomputation {delta}s before its expiration",
            context([
                ("key", Value::String(PhpString::from(item.get_key()))),
                ("delta", Value::from(format!("{:.1}", expiry - now))),
            ]),
        );
    }
    Ok(true)
}

/// `microtime(true)` (php-value's clock, which a test can mock as
/// phpunit-bridge's `ClockMock` does).
fn microtime() -> f64 {
    php2rs_compatibility_tools::value::clock::microtime()
}

/// `random_int(1, PHP_INT_MAX)`; an error where PHP throws
/// `\Random\RandomException` (no source of randomness).
fn random_int() -> Result<i64, Throwable> {
    loop {
        let mut bytes = [0u8; 8];
        getrandom::fill(&mut bytes)
            .map_err(|e| Throwable::from(Box::new(e) as Box<dyn Error + Send + Sync>))?;
        let n = i64::from_le_bytes(bytes) & i64::MAX;
        if n != 0 {
            return Ok(n);
        }
    }
}
