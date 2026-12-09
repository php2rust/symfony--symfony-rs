//! Port of Symfony\Bundle\FrameworkBundle\CacheWarmer\CachePoolClearerCacheWarmer.php:
//! clears the named cache pools when the cache is warmed up.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/CachePoolClearerCacheWarmer.php

use php_value::value::{PhpObject, Thrown};
use php_value::{Object, PhpArray, Value};
use symfony_http_kernel::cache_clearer::Psr6CacheClearer;
use symfony_http_kernel::cache_warmer::CACHE_WARMER_INTERFACE;

/// `Symfony\Bundle\FrameworkBundle\CacheWarmer\CachePoolClearerCacheWarmer`.
pub const CACHE_POOL_CLEARER_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\CachePoolClearerCacheWarmer";

/// `final class CachePoolClearerCacheWarmer implements CacheWarmerInterface`:
/// the clearer (a `Psr6CacheClearer` object) and the pool names.
#[derive(Debug, Clone)]
pub struct CachePoolClearerCacheWarmer {
    pool_clearer: Object,
    pools: Vec<String>,
}

impl CachePoolClearerCacheWarmer {
    /// `new CachePoolClearerCacheWarmer($poolClearer, $pools)`: upstream's
    /// `TypeError` when `$poolClearer` is no `Psr6CacheClearer`.
    pub fn new(pool_clearer: Value, pools: Vec<String>) -> Result<Self, Thrown> {
        match pool_clearer {
            Value::Object(object) if object.downcast_ref::<Psr6CacheClearer>().is_some() => {
                Ok(Self {
                    pool_clearer: object,
                    pools,
                })
            }
            other => Err(Thrown::new(
                "TypeError",
                format!(
                    "{CACHE_POOL_CLEARER_CACHE_WARMER}::__construct(): Argument #1 ($poolClearer) must be of type {}, {} given",
                    Psr6CacheClearer::CLASS,
                    other.debug_type()
                ),
                0,
            )),
        }
    }

    fn clearer(&self) -> &Psr6CacheClearer {
        self.pool_clearer
            .downcast_ref::<Psr6CacheClearer>()
            .unwrap_or_else(|| unreachable!("checked by new()"))
    }

    /// `warmUp($cacheDir, $buildDir)`: clears each pool the clearer has;
    /// no files to preload.
    pub fn warm_up(
        &self,
        _cache_dir: &str,
        _build_dir: Option<&str>,
    ) -> Result<Vec<String>, Thrown> {
        let clearer = self.clearer();
        for pool in &self.pools {
            if clearer.has_pool(pool) {
                clearer.clear_pool(pool)?;
            }
        }
        Ok(Vec::new())
    }

    /// `isOptional()`: optional cache warmers are not run when handling
    /// the request.
    pub const fn is_optional() -> bool {
        false
    }
}

impl PhpObject for CachePoolClearerCacheWarmer {
    fn class(&self) -> &str {
        CACHE_POOL_CLEARER_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [CACHE_POOL_CLEARER_CACHE_WARMER, CACHE_WARMER_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "warmUp", "isOptional"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "warmup" => self
                .warm_up("", None)
                .map(|files| Value::Array(PhpArray::list(files.into_iter().map(Value::from)))),
            "isoptional" => Ok(Value::Bool(Self::is_optional())),
            _ => return None,
        })
    }
}
