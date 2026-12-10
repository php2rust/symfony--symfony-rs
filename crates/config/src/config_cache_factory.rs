//! Port of Symfony\Component\Config\ConfigCacheFactoryInterface.php,
//! ConfigCacheFactory.php and ResourceCheckerConfigCacheFactory.php:
//! `cache($file, $callable)` makes the cache and calls `callable` with it
//! when it is not fresh. A callable is a Rust closure by type, so
//! upstream's `TypeError` for a non-callable cannot occur.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config ConfigCacheFactoryInterface.php ConfigCacheFactory.php ResourceCheckerConfigCacheFactory.php

use std::sync::Arc;

use crate::Error;
use crate::config_cache::{
    ConfigCache, ConfigCacheInterface, ResourceCheckerConfigCache, ResourceCheckerInterface,
    ResourceClasses,
};

/// The callback a factory calls to fill a cache that is not fresh.
pub type Fill<'a> = &'a mut dyn FnMut(&mut dyn ConfigCacheInterface) -> Result<(), Error>;

/// `ConfigCacheFactoryInterface`.
pub trait ConfigCacheFactoryInterface {
    /// `cache($file, $callable)`.
    fn cache(
        &self,
        file: &[u8],
        callable: Fill<'_>,
    ) -> Result<Box<dyn ConfigCacheInterface>, Error>;
}

/// `new ConfigCacheFactory($debug)`.
#[derive(Debug, Clone)]
pub struct ConfigCacheFactory {
    debug: bool,
    classes: ResourceClasses,
}

impl ConfigCacheFactory {
    pub fn new(debug: bool) -> Self {
        Self {
            debug,
            classes: ResourceClasses::default(),
        }
    }

    /// The classes the caches' meta files may name.
    #[must_use]
    pub fn with_classes(mut self, classes: ResourceClasses) -> Self {
        self.classes = classes;
        self
    }
}

impl ConfigCacheFactoryInterface for ConfigCacheFactory {
    fn cache(
        &self,
        file: &[u8],
        callable: Fill<'_>,
    ) -> Result<Box<dyn ConfigCacheInterface>, Error> {
        let mut cache =
            ConfigCache::new(file, self.debug, None, None).with_classes(self.classes.clone());
        if !cache.is_fresh()? {
            callable(&mut cache)?;
        }
        Ok(Box::new(cache))
    }
}

/// The `iterable $resourceCheckers` of a factory: read again for each
/// cache, as PHP iterates a generator again.
pub type ResourceCheckers =
    Arc<dyn Fn() -> Result<Vec<Arc<dyn ResourceCheckerInterface>>, Error> + Send + Sync>;

/// `new ResourceCheckerConfigCacheFactory($resourceCheckers)`.
#[derive(Clone)]
pub struct ResourceCheckerConfigCacheFactory {
    resource_checkers: ResourceCheckers,
    classes: ResourceClasses,
}

impl ResourceCheckerConfigCacheFactory {
    pub fn new(
        resource_checkers: impl IntoIterator<Item = Arc<dyn ResourceCheckerInterface>>,
    ) -> Self {
        let resource_checkers: Vec<_> = resource_checkers.into_iter().collect();
        Self::lazy(Arc::new(move || Ok(resource_checkers.clone())))
    }

    /// A factory whose checkers `resource_checkers` gives when a cache is
    /// made (a container's tagged iterator, which cannot be read while
    /// the container creates the factory).
    #[must_use]
    pub fn lazy(resource_checkers: ResourceCheckers) -> Self {
        Self {
            resource_checkers,
            classes: ResourceClasses::default(),
        }
    }

    /// The classes the caches' meta files may name.
    #[must_use]
    pub fn with_classes(mut self, classes: ResourceClasses) -> Self {
        self.classes = classes;
        self
    }
}

impl ConfigCacheFactoryInterface for ResourceCheckerConfigCacheFactory {
    fn cache(
        &self,
        file: &[u8],
        callable: Fill<'_>,
    ) -> Result<Box<dyn ConfigCacheInterface>, Error> {
        let mut cache = ResourceCheckerConfigCache::new(file, (self.resource_checkers)()?, None)
            .with_classes(self.classes.clone());
        if !cache.is_fresh()? {
            callable(&mut cache)?;
        }
        Ok(Box::new(cache))
    }
}
