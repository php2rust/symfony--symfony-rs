//! Port of Symfony\Bundle\FrameworkBundle\CacheWarmer\SerializerCacheWarmer.php,
//! as far as a booted kernel uses it: the `serializer.mapping.cache_warmer`
//! service is created with the other cache warmers and is optional.
//! Writing the metadata cache file
//! (`warmUp()` with a build directory) is not ported: it needs
//! `PhpArrayAdapter` over exported metadata objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/SerializerCacheWarmer.php

use php_value::value::{PhpObject, Thrown};
use php_value::{PhpArray, Value};
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};

/// `SerializerCacheWarmer::class`.
pub const SERIALIZER_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\SerializerCacheWarmer";

const ABSTRACT_PHP_FILE_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\AbstractPhpFileCacheWarmer";

/// `SerializerCacheWarmer`: the serializer metadata loaders and the PHP
/// file of the metadata cache.
#[derive(Debug)]
pub struct SerializerCacheWarmer {
    loaders: Value,
    php_array_file: String,
}

impl SerializerCacheWarmer {
    /// `new SerializerCacheWarmer($loaders, $phpArrayFile)`.
    pub const fn new(loaders: Value, php_array_file: String) -> Self {
        Self {
            loaders,
            php_array_file,
        }
    }

    /// The metadata loaders (an array of loader services).
    pub const fn loaders(&self) -> &Value {
        &self.loaders
    }

    /// The PHP file of the metadata cache.
    pub fn php_array_file(&self) -> &str {
        &self.php_array_file
    }

    /// `isOptional()`.
    pub const fn is_optional() -> bool {
        true
    }

    /// `warmUp($cacheDir, $buildDir)`: nothing to do without a build
    /// directory (`doWarmUp()` returns false).
    ///
    /// # Errors
    ///
    /// A `LogicException` with a build directory: the metadata cache file
    /// is not ported.
    pub fn warm_up(&self, _cache_dir: &str, build_dir: Option<&str>) -> Result<Value, Thrown> {
        if build_dir.is_none_or(|dir| dir.is_empty() || dir == "0") {
            return Ok(Value::Array(PhpArray::new()));
        }
        Err(Thrown::new(
            "LogicException",
            format!(
                "Warming up the serializer metadata cache (\"{}\") is not ported.",
                self.php_array_file
            ),
            0,
        ))
    }
}

impl PhpObject for SerializerCacheWarmer {
    fn class(&self) -> &str {
        SERIALIZER_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            SERIALIZER_CACHE_WARMER,
            ABSTRACT_PHP_FILE_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
            WARMABLE_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "warmUp", "isOptional"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let string = |value: &Value| {
            value
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned())
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "warmup" => {
                let cache_dir = arguments.first().and_then(string).unwrap_or_default();
                let build_dir = arguments.get(1).filter(|v| !v.is_null()).and_then(string);
                self.warm_up(&cache_dir, build_dir.as_deref())
            }
            "isoptional" => Ok(Value::Bool(Self::is_optional())),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use php_value::{PhpArray, Value};
    use symfony_dependency_injection::class_metadata::ClassRegistry;

    use super::SERIALIZER_CACHE_WARMER;

    #[test]
    fn the_constructor_makes_an_optional_warmer_that_needs_no_build_directory() {
        let mut registry = ClassRegistry::new();
        super::super::register_classes(&mut registry);
        let mut arguments = PhpArray::new();
        arguments.insert(0, Value::Array(PhpArray::new()));
        arguments.insert(1, Value::from("/tmp/serializer.php"));
        let warmer = registry
            .class(SERIALIZER_CACHE_WARMER)
            .and_then(|c| c.constructor.clone())
            .map(|c| c.call(&arguments))
            .and_then(Result::ok)
            .unwrap_or_default();
        let Some(object) = warmer.as_object() else {
            panic!("no warmer");
        };
        assert_eq!(
            Some(Ok(Value::Bool(true))),
            object.call_method("isOptional", &[])
        );
        assert_eq!(
            Some(Ok(Value::Array(PhpArray::new()))),
            object.call_method("warmUp", &[Value::from("/tmp/cache")])
        );
    }
}
