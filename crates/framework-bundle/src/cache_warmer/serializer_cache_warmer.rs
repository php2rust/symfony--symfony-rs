//! Port of Symfony\Bundle\FrameworkBundle\CacheWarmer\SerializerCacheWarmer.php:
//! warms up the serializer metadata of the classes the XML, YAML and
//! attribute loaders map, in the PHP file of a `PhpArrayAdapter`. The
//! `serializer.mapping.cache_warmer` service is created with the other
//! cache warmers and is optional.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/SerializerCacheWarmer.php

use std::sync::Arc;

use php_value::value::{PhpObject, Thrown};
use php_value::{PhpArray, Value};
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};
use symfony_serializer::cache_warmer::SerializerCacheWarmer as Component;
use symfony_serializer::dependency_injection::service_objects::Shared;
use symfony_serializer::mapping::loader::LoaderInterface;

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
    /// directory (`doWarmUp()` returns false). Returns the classes to
    /// preload (none).
    ///
    /// # Errors
    ///
    /// A loader that is not a serializer loader, what loading the
    /// metadata of an existing class throws, and the adapter's errors.
    pub fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Value, Thrown> {
        let loaders = self.loader_list()?;
        let warmer = Component::new(loaders, self.php_array_file.as_str(), Value::Null, None);
        let classes = warmer.warm_up(cache_dir, build_dir)?;
        Ok(Value::Array(PhpArray::list(
            classes.into_iter().map(Value::from),
        )))
    }

    /// The loaders of `$loaders`.
    fn loader_list(&self) -> Result<Vec<Arc<dyn LoaderInterface>>, Thrown> {
        let Value::Array(loaders) = &self.loaders else {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "{SERIALIZER_CACHE_WARMER}::__construct(): Argument #1 ($loaders) must be of type array, {} given",
                    self.loaders.debug_type()
                ),
                0,
            ));
        };
        loaders
            .values()
            .map(|loader| {
                Shared::<dyn LoaderInterface>::of(loader).ok_or_else(|| {
                    Thrown::new(
                        "LogicException",
                        format!(
                            "{SERIALIZER_CACHE_WARMER} takes no {} as a loader in this port.",
                            loader
                                .as_object()
                                .map_or_else(|| loader.debug_type(), |o| o.class().to_owned())
                        ),
                        0,
                    )
                })
            })
            .collect()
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
