//! Port of PropertyInfoCacheWarmer.php: warms up the property info of a
//! list of classes, in the PHP file of a `PhpArrayAdapter`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-info CacheWarmer/PropertyInfoCacheWarmer.php

use std::collections::BTreeSet;
use std::sync::Arc;

use php_value::reflection::Visibility;
use php_value::value::Thrown;
use php_value::{PhpArray, PhpObject, Value};
use symfony_cache::ArrayAdapter;
use symfony_cache::cache_warmer::abstract_php_file_cache_warmer::{
    self, ABSTRACT_PHP_FILE_CACHE_WARMER,
};
use symfony_cache::cache_warmer::register_exported_types;
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};
use symfony_type_info::{Exception, class_table};

use crate::dependency_injection::extractor_objects::{
    PropertyInfoService, SharedPropertyInfo, values_of,
};
use crate::{
    Context, PropertyAccessExtractor, PropertyInfoCacheExtractor, PropertyListExtractor,
    PropertyNameExtractor, PropertyTypeExtractor,
};

/// `PropertyInfoCacheWarmer::class`.
pub const PROPERTY_INFO_CACHE_WARMER: &str =
    "Symfony\\Component\\PropertyInfo\\CacheWarmer\\PropertyInfoCacheWarmer";

/// Warms up the property info of a list of classes.
#[derive(Debug)]
pub struct PropertyInfoCacheWarmer {
    extractor: Arc<dyn PropertyInfoService>,
    classes: Vec<String>,
    php_array_file: String,
    class_providers: Value,
}

impl PropertyInfoCacheWarmer {
    /// `new PropertyInfoCacheWarmer($extractor, $classes, $phpArrayFile,
    /// $classProviders)`: the providers are an iterable of iterables of
    /// class names.
    pub fn new(
        extractor: Arc<dyn PropertyInfoService>,
        classes: Vec<String>,
        php_array_file: impl Into<String>,
        class_providers: Value,
    ) -> Self {
        Self {
            extractor,
            classes,
            php_array_file: php_array_file.into(),
            class_providers,
        }
    }

    /// `isOptional()`.
    pub const fn is_optional() -> bool {
        true
    }

    /// `warmUp($cacheDir, $buildDir)`: the classes to preload (none).
    ///
    /// # Errors
    ///
    /// A class provider that is not iterable, what an extractor throws for
    /// a class that exists, and the adapter's errors.
    pub fn warm_up(
        &self,
        _cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Result<Vec<String>, Thrown> {
        register_exported_types();
        abstract_php_file_cache_warmer::warm_up(&self.php_array_file, |array_adapter| {
            self.do_warm_up(array_adapter, build_dir)
        })
    }

    /// `doWarmUp($cacheDir, $arrayAdapter, $buildDir)`.
    fn do_warm_up(
        &self,
        array_adapter: &ArrayAdapter,
        build_dir: Option<&str>,
    ) -> Result<bool, Thrown> {
        if build_dir.is_none_or(|dir| dir.is_empty() || dir == "0") {
            return Ok(false);
        }

        // the same keys as at runtime, since the values are computed through the same caching extractor
        let extractor = PropertyInfoCacheExtractor::new(
            SharedPropertyInfo(Arc::clone(&self.extractor)),
            array_adapter.clone(),
        );

        let thrown =
            |e: symfony_dependency_injection::Error| Thrown::new(e.class(), e.message(), 0);
        let mut classes: BTreeSet<String> = self.classes.iter().cloned().collect();
        for provider in values_of(&self.class_providers).map_err(thrown)? {
            if !is_iterable(&provider) {
                return Err(Thrown::new(
                    "LogicException",
                    format!(
                        "Property info warmup class providers must be iterable, \"{}\" given.",
                        provider.debug_type()
                    ),
                    0,
                ));
            }
            for class in provided_classes(&provider)? {
                if let Some(class) = class.to_php_string() {
                    classes.insert(class.to_string_lossy().into_owned());
                }
            }
        }

        for class in &classes {
            if let Err(e) = warm_up_class(&extractor, class) {
                abstract_php_file_cache_warmer::ignore_autoload_exception(
                    class,
                    Thrown::new(e.class(), e.message(), 0),
                )?;
            }
        }

        Ok(true)
    }
}

/// The questions about one class, whose answers `extractor` caches.
fn warm_up_class(
    extractor: &PropertyInfoCacheExtractor<SharedPropertyInfo, ArrayAdapter>,
    class: &str,
) -> Result<(), Exception> {
    let context = Context::default();
    for property in extractor
        .get_properties(class, &context)?
        .unwrap_or_default()
    {
        extractor.is_readable(class, &property, &context)?;
        extractor.is_writable(class, &property, &context)?;
        extractor.get_type(class, &property, &context)?;
    }
    // `new \ReflectionClass($class)`: a class that does not exist throws,
    // and the exception is ignored
    let methods = class_table::get(class).map_or_else(Vec::new, |entry| {
        entry
            .info
            .methods
            .iter()
            .filter(|method| method.visibility == Visibility::Public)
            .map(|method| method.name.clone())
            .collect::<Vec<_>>()
    });
    for method in methods {
        extractor.get_property_name(class, &method, &context)?;
    }
    Ok(())
}

/// `is_iterable($provider)`.
fn is_iterable(provider: &Value) -> bool {
    match provider {
        Value::Array(_) => true,
        Value::Object(object) => object.instance_of("Traversable"),
        _ => false,
    }
}

/// The class names a provider gives.
fn provided_classes(provider: &Value) -> Result<Vec<Value>, Thrown> {
    match provider {
        Value::Array(classes) => Ok(classes.values().cloned().collect()),
        Value::Object(object) => {
            let items = object.traverse().unwrap_or_else(|| Ok(Vec::new()))?;
            Ok(items.into_iter().map(|(_, class)| class).collect())
        }
        _ => Ok(Vec::new()),
    }
}

impl PhpObject for PropertyInfoCacheWarmer {
    fn class(&self) -> &str {
        PROPERTY_INFO_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            PROPERTY_INFO_CACHE_WARMER,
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
        abstract_php_file_cache_warmer::call_method(name, arguments, |cache_dir, build_dir| {
            self.warm_up(cache_dir, build_dir)
        })
    }
}
