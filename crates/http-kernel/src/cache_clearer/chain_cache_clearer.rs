//! Port of Symfony\Component\HttpKernel\CacheClearer\ChainCacheClearer.php:
//! calls `clear()` on each of its clearers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel CacheClearer/ChainCacheClearer.php

use php2rs_compatibility_tools::value::reflection::engine::call;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::RewindableGenerator;

use super::CACHE_CLEARER_INTERFACE;

/// `class ChainCacheClearer implements CacheClearerInterface`: the
/// clearers as the container gives them (an array or an iterable
/// object).
#[derive(Debug, Clone)]
pub struct ChainCacheClearer {
    clearers: Value,
}

impl ChainCacheClearer {
    /// `ChainCacheClearer::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\CacheClearer\\ChainCacheClearer";

    /// `new ChainCacheClearer($clearers)`.
    pub const fn new(clearers: Value) -> Self {
        Self { clearers }
    }

    /// `foreach ($this->clearers as $clearer)`.
    fn clearers(&self) -> Result<Vec<Value>, Thrown> {
        match &self.clearers {
            Value::Array(array) => Ok(array.values().cloned().collect()),
            Value::Object(object) => {
                if let Some(generator) = object.downcast_ref::<RewindableGenerator>() {
                    return generator
                        .get_iterator()
                        .map(|pair| {
                            pair.map(|(_, value)| value)
                                .map_err(|e| Thrown::new(e.class(), e.message(), e.code()))
                        })
                        .collect();
                }
                match object.traverse() {
                    Some(pairs) => Ok(pairs?.into_iter().map(|(_, value)| value).collect()),
                    None => Ok(Vec::new()),
                }
            }
            _ => Ok(Vec::new()),
        }
    }

    /// `clear($cacheDir)`: `$clearer->clear($cacheDir)` for each clearer.
    pub fn clear(&self, cache_dir: &str) -> Result<(), Thrown> {
        for clearer in self.clearers()? {
            match &clearer {
                Value::Object(object) => {
                    call(object, "clear", &[Value::from(cache_dir)])?;
                }
                other => {
                    return Err(Thrown::new(
                        "Error",
                        format!(
                            "Call to a member function clear() on {}",
                            other.debug_type()
                        ),
                        0,
                    ));
                }
            }
        }
        Ok(())
    }
}

impl PhpObject for ChainCacheClearer {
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
        vec!["clear".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("clear") {
            return None;
        }
        let cache_dir = arguments
            .first()
            .and_then(Value::to_php_string)
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        Some(self.clear(&cache_dir).map(|()| Value::Null))
    }
}
