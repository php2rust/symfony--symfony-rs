//! Port of ValidatorCacheWarmer.php: warms up the metadata of the classes
//! that the mapping files and the class providers name, in the PHP file
//! of a `PhpArrayAdapter`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator CacheWarmer/ValidatorCacheWarmer.php

use std::collections::BTreeSet;
use std::sync::Arc;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_cache::ArrayAdapter;
use symfony_cache::cache_warmer::abstract_php_file_cache_warmer::{
    self, ABSTRACT_PHP_FILE_CACHE_WARMER,
};
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};

use super::register_exported_classes;
use crate::dependency_injection::validator_services::ValidatorBuilderObject;
use crate::mapping::factory::MetadataFactoryInterface as _;
use crate::mapping::factory::lazy_loading_metadata_factory::LazyLoadingMetadataFactory;
use crate::mapping::loader::{LoaderChain, LoaderInterface};

/// `ValidatorCacheWarmer::class`.
pub const VALIDATOR_CACHE_WARMER: &str =
    "Symfony\\Component\\Validator\\CacheWarmer\\ValidatorCacheWarmer";

/// Warms up XML and YAML validator metadata, and the metadata of the
/// classes that the providers name.
#[derive(Debug)]
pub struct ValidatorCacheWarmer {
    validator_builder: Value,
    php_array_file: String,
    class_providers: Value,
}

impl ValidatorCacheWarmer {
    /// `new ValidatorCacheWarmer($validatorBuilder, $phpArrayFile,
    /// $classProviders)`: the builder is a [`ValidatorBuilderObject`], the
    /// providers are an iterable of iterables of class names.
    pub fn new(
        validator_builder: Value,
        php_array_file: impl Into<String>,
        class_providers: Value,
    ) -> Self {
        Self {
            validator_builder,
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
    /// A builder that is not a `ValidatorBuilder`, a class provider that
    /// is not iterable, what loading the metadata of a class that exists
    /// throws, and the adapter's errors.
    pub fn warm_up(
        &self,
        _cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Result<Vec<String>, Thrown> {
        register_exported_classes();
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

        let loaders = ValidatorBuilderObject::loaders_of(&self.validator_builder).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                format!(
                    "{VALIDATOR_CACHE_WARMER}::__construct(): Argument #1 ($validatorBuilder) must be of type Symfony\\Component\\Validator\\ValidatorBuilder, {} given",
                    self.validator_builder.debug_type()
                ),
                0,
            )
        })?;
        let metadata_factory = LazyLoadingMetadataFactory::with_cache(
            Some(Arc::new(LoaderChain::new(loaders.clone()))),
            Some(Arc::new(array_adapter.clone())),
        );

        let mut classes = BTreeSet::new();
        for loader in extract_supported_loaders(&loaders) {
            let mapped_classes = loader
                .mapped_classes()
                .unwrap_or_else(|| Ok(Vec::new()))
                .map_err(|e| e.to_thrown())?;
            classes.extend(mapped_classes);
        }
        let providers = abstract_php_file_cache_warmer::items_of(&self.class_providers)?;
        classes.extend(abstract_php_file_cache_warmer::provided_classes(
            providers.unwrap_or_default(),
            "Validator",
        )?);

        for name in &classes {
            let class = Value::from(name.as_str());
            if metadata_factory.has_metadata_for(&class)
                && let Err(e) = metadata_factory.get_metadata_for(&class)
            {
                abstract_php_file_cache_warmer::ignore_autoload_exception(name, e.to_thrown())?;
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
        abstract_php_file_cache_warmer::call_method(name, arguments, |cache_dir, build_dir| {
            self.warm_up(cache_dir, build_dir)
        })
    }
}
