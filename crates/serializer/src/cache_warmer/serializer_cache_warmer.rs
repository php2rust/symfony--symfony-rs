//! Port of SerializerCacheWarmer.php: warms up the metadata of the classes
//! that the mapping files and the class providers name, in the PHP file
//! of a `PhpArrayAdapter`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer CacheWarmer/SerializerCacheWarmer.php

use std::collections::BTreeSet;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_cache::cache_warmer::abstract_php_file_cache_warmer::{
    self, ABSTRACT_PHP_FILE_CACHE_WARMER,
};
use symfony_cache::{AdapterInterface, ArrayAdapter};
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};

use super::register_exported_classes;
use crate::ClassOrObject;
use crate::mapping::factory::{
    CacheClassMetadataFactory, ClassMetadataFactory, ClassMetadataFactoryInterface as _,
};
use crate::mapping::loader::{LoaderChain, LoaderInterface};

/// `SerializerCacheWarmer::class`.
pub const SERIALIZER_CACHE_WARMER: &str =
    "Symfony\\Component\\Serializer\\CacheWarmer\\SerializerCacheWarmer";

/// Warms up XML and YAML serializer metadata, and the metadata of the
/// classes that the providers name.
pub struct SerializerCacheWarmer {
    loaders: Vec<Arc<dyn LoaderInterface>>,
    php_array_file: String,
    class_providers: Value,
    fallback_pool: Option<Arc<dyn AdapterInterface>>,
}

impl std::fmt::Debug for SerializerCacheWarmer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SerializerCacheWarmer")
            .field("php_array_file", &self.php_array_file)
            .field("class_providers", &self.class_providers)
            .finish_non_exhaustive()
    }
}

impl SerializerCacheWarmer {
    /// `new SerializerCacheWarmer($loaders, $phpArrayFile, $classProviders,
    /// $fallbackPool)`: the providers are an iterable of iterables of class
    /// names.
    pub fn new(
        loaders: Vec<Arc<dyn LoaderInterface>>,
        php_array_file: impl Into<String>,
        class_providers: Value,
        fallback_pool: Option<Arc<dyn AdapterInterface>>,
    ) -> Self {
        Self {
            loaders,
            php_array_file: php_array_file.into(),
            class_providers,
            fallback_pool,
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
    /// A class provider that is not iterable, what loading the metadata of
    /// a class that exists throws, and the adapter's errors.
    pub fn warm_up(
        &self,
        _cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Result<Vec<String>, Thrown> {
        register_exported_classes();
        abstract_php_file_cache_warmer::warm_up_then(
            &self.php_array_file,
            |array_adapter| self.do_warm_up(array_adapter, build_dir),
            |values| self.delete_fallback_items(values),
        )
    }

    /// `$this->fallbackPool?->deleteItems(array_keys($values))`.
    fn delete_fallback_items(&self, values: &PhpArray) -> Result<(), Thrown> {
        let Some(pool) = &self.fallback_pool else {
            return Ok(());
        };
        let keys: Vec<Vec<u8>> = values.keys().map(|key| key.bytes().to_vec()).collect();
        let keys: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
        pool.delete_items(&keys)
            .map(drop)
            .map_err(|e| abstract_php_file_cache_warmer::cache_thrown(&e))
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

        let metadata_factory = CacheClassMetadataFactory::new(
            Arc::new(ClassMetadataFactory::new(Arc::new(LoaderChain::new(
                self.loaders.clone(),
            )))),
            Arc::new(array_adapter.clone()),
        );

        let mut classes = BTreeSet::new();
        for loader in extract_supported_loaders(&self.loaders) {
            let mapped_classes = loader
                .mapped_classes()
                .unwrap_or_else(|| Ok(Vec::new()))
                .map_err(|e| e.to_thrown())?;
            classes.extend(mapped_classes);
        }
        let providers = abstract_php_file_cache_warmer::items_of(&self.class_providers)?;
        classes.extend(abstract_php_file_cache_warmer::provided_classes(
            providers.unwrap_or_default(),
            "Serializer",
        )?);

        for class in &classes {
            if let Err(e) = metadata_factory.get_metadata_for(ClassOrObject::Class(class)) {
                abstract_php_file_cache_warmer::ignore_autoload_exception(class, e.to_thrown())?;
            }
        }

        Ok(true)
    }
}

/// `extractSupportedLoaders($loaders)`: the loaders with
/// `getMappedClasses()`, and those of the chains among them.
fn extract_supported_loaders(
    loaders: &[Arc<dyn LoaderInterface>],
) -> Vec<Arc<dyn LoaderInterface>> {
    let mut supported_loaders = Vec::new();

    for loader in loaders {
        if loader.mapped_classes().is_some() {
            supported_loaders.push(Arc::clone(loader));
        } else if let Some(chained) = loader.chained_loaders() {
            supported_loaders.extend(extract_supported_loaders(chained));
        }
    }

    supported_loaders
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
        abstract_php_file_cache_warmer::call_method(name, arguments, |cache_dir, build_dir| {
            self.warm_up(cache_dir, build_dir)
        })
    }
}
