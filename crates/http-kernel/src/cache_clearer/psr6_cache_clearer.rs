//! Port of Symfony\Component\HttpKernel\CacheClearer\Psr6CacheClearer.php:
//! clears PSR-6 cache pools, all of them or one by name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel CacheClearer/Psr6CacheClearer.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::reflection::engine::call;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::CACHE_CLEARER_INTERFACE;

/// `class Psr6CacheClearer implements CacheClearerInterface`: the pools
/// by name, objects called by method name.
#[derive(Debug, Clone, Default)]
pub struct Psr6CacheClearer {
    pools: PhpArray,
}

/// `$pool->clear()`.
fn clear(pool: &Value) -> Result<Value, Thrown> {
    match pool {
        Value::Object(pool) => call(pool, "clear", &[]),
        other => Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function clear() on {}",
                other.debug_type()
            ),
            0,
        )),
    }
}

/// `new \InvalidArgumentException(sprintf('Cache pool not found: "%s".', $name))`.
fn not_found(name: &str) -> Thrown {
    Thrown::new(
        "InvalidArgumentException",
        format!("Cache pool not found: \"{name}\"."),
        0,
    )
}

impl Psr6CacheClearer {
    /// `Psr6CacheClearer::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\CacheClearer\\Psr6CacheClearer";

    /// `new Psr6CacheClearer($pools)`.
    pub const fn new(pools: PhpArray) -> Self {
        Self { pools }
    }

    /// `hasPool($name)`: `isset($this->pools[$name])`.
    pub fn has_pool(&self, name: &str) -> bool {
        self.pools
            .get(&Key::from(name))
            .is_some_and(|pool| !pool.is_null())
    }

    /// `getPool($name)`.
    pub fn get_pool(&self, name: &str) -> Result<Value, Thrown> {
        if !self.has_pool(name) {
            return Err(not_found(name));
        }
        Ok(self
            .pools
            .get(&Key::from(name))
            .cloned()
            .unwrap_or_default())
    }

    /// `clearPool($name)`: what the pool's `clear()` returns.
    pub fn clear_pool(&self, name: &str) -> Result<Value, Thrown> {
        let pool = self.get_pool(name)?;
        clear(&pool)
    }

    /// `clear($cacheDir)`: clears every pool.
    pub fn clear(&self, _cache_dir: &str) -> Result<(), Thrown> {
        for pool in self.pools.values() {
            clear(pool)?;
        }
        Ok(())
    }
}

/// `(string) $argument` of a string parameter.
fn string_argument(arguments: &[Value]) -> String {
    arguments
        .first()
        .and_then(Value::to_php_string)
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

impl PhpObject for Psr6CacheClearer {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(Self::CLASS)
            || class.eq_ignore_ascii_case(CACHE_CLEARER_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        ["hasPool", "getPool", "clearPool", "clear"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "haspool" => Ok(Value::Bool(self.has_pool(&string_argument(arguments)))),
            "getpool" => self.get_pool(&string_argument(arguments)),
            "clearpool" => self.clear_pool(&string_argument(arguments)),
            "clear" => self
                .clear(&string_argument(arguments))
                .map(|()| Value::Null),
            _ => return None,
        })
    }
}
