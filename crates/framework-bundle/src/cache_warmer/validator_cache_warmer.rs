//! `ValidatorCacheWarmer` (and its `AbstractPhpFileCacheWarmer`), as far
//! as a booted kernel uses it: the `validator.mapping.cache_warmer`
//! service is created with the other cache warmers and is optional.
//! Writing the metadata cache file
//! (`warmUp()` with a build directory) is not ported: it needs
//! `PhpArrayAdapter` over exported metadata objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use php_value::value::{PhpObject, Thrown};
use php_value::{PhpArray, Value};
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};

/// `ValidatorCacheWarmer::class`.
pub const VALIDATOR_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\ValidatorCacheWarmer";

const ABSTRACT_PHP_FILE_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\AbstractPhpFileCacheWarmer";

/// `ValidatorCacheWarmer`: the builder (`validator.builder`) and the PHP
/// file of the metadata cache.
#[derive(Debug)]
pub struct ValidatorCacheWarmer {
    validator_builder: Value,
    php_array_file: String,
}

impl ValidatorCacheWarmer {
    /// `new ValidatorCacheWarmer($validatorBuilder, $phpArrayFile)`.
    pub const fn new(validator_builder: Value, php_array_file: String) -> Self {
        Self {
            validator_builder,
            php_array_file,
        }
    }

    /// The `validator.builder` the warmer reads the loaders of.
    pub const fn validator_builder(&self) -> &Value {
        &self.validator_builder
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
                "Warming up the validator metadata cache (\"{}\") is not ported.",
                self.php_array_file
            ),
            0,
        ))
    }
}

impl PhpObject for ValidatorCacheWarmer {
    fn class(&self) -> &str {
        VALIDATOR_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            VALIDATOR_CACHE_WARMER,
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
