//! Port of Symfony\Component\Routing\Loader\DelegatingLoader.php:
//! a `DelegatingLoader` that adds default options and requirements to
//! the routes it loads, and then gives the routes to its processors.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/DelegatingLoader.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::exception::loader_load_exception;
use symfony_config::loader::{LoaderInterface, LoaderResolverInterface};
use symfony_config::{Class, Error};

use crate::route_collection::{ROUTE_COLLECTION_CLASS, RouteCollectionObject};

/// `Symfony\Component\Routing\Loader\DelegatingLoader`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\DelegatingLoader";

/// One of the `$processors`: it is called with the loaded routes, after
/// the default options and requirements are added.
pub type Processor = Arc<dyn Fn(&Arc<RouteCollectionObject>) -> Result<(), Error> + Send + Sync>;

/// `DelegatingLoader`.
pub struct DelegatingLoader {
    base: Arc<symfony_config::loader::DelegatingLoader>,
    loading: AtomicBool,
    default_options: PhpArray,
    default_requirements: PhpArray,
    processors: Vec<Processor>,
}

impl std::fmt::Debug for DelegatingLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DelegatingLoader")
            .field("default_options", &self.default_options)
            .field("default_requirements", &self.default_requirements)
            .finish_non_exhaustive()
    }
}

/// PHP's `$a + $b`.
fn union(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut union = a.clone();
    for (key, value) in b.iter() {
        if union.get(key).is_none() {
            union.insert(key.clone(), value.clone());
        }
    }
    union
}

/// Resets `$this->loading` when `parent::load()` ends (`finally`).
struct Loading<'a>(&'a AtomicBool);

impl Drop for Loading<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl DelegatingLoader {
    /// `new DelegatingLoader($resolver, $defaultOptions = [],
    /// $defaultRequirements = [], $processors = [])`.
    pub fn new(
        resolver: Arc<dyn LoaderResolverInterface>,
        default_options: PhpArray,
        default_requirements: PhpArray,
        processors: Vec<Processor>,
    ) -> Arc<Self> {
        Arc::new(Self {
            base: symfony_config::loader::DelegatingLoader::new(resolver),
            loading: AtomicBool::new(false),
            default_options,
            default_requirements,
            processors,
        })
    }

    /// `load($resource, $type)`: the collection the resolved loader
    /// returns, with the default options and requirements added to each
    /// route, after its processors.
    pub fn load_collection(
        &self,
        resource: &Value,
        r#type: Option<&[u8]>,
    ) -> Result<Arc<RouteCollectionObject>, Error> {
        if self.loading.swap(true, Ordering::SeqCst) {
            return Err(loader_load_exception(resource, None, 0, None, r#type));
        }
        let loaded = {
            let _loading = Loading(&self.loading);
            self.base.load(resource, r#type)?
        };
        let collection = RouteCollectionObject::of(&loaded).ok_or_else(|| {
            Error::new(
                Class::TypeError,
                format!(
                    "{CLASS}::load(): Return value must be of type {ROUTE_COLLECTION_CLASS}, {} returned",
                    loaded.debug_type()
                ),
            )
        })?;

        if !self.default_options.is_empty() || !self.default_requirements.is_empty() {
            let mut routes = collection.lock();
            let names: Vec<_> = routes.all().into_iter().map(|(n, _)| n.clone()).collect();
            for name in names {
                let Ok(Some(route)) = routes.get_mut(name.as_bytes()) else {
                    continue;
                };
                if !self.default_options.is_empty() {
                    let options = union(route.options(), &self.default_options);
                    route.set_options(&options);
                }
                if !self.default_requirements.is_empty() {
                    let requirements = union(route.requirements(), &self.default_requirements);
                    route
                        .set_requirements(&requirements)
                        .map_err(super::config_error)?;
                }
            }
        }
        for processor in &self.processors {
            processor(&collection)?;
        }

        Ok(collection)
    }
}

impl LoaderInterface for DelegatingLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, r#type: Option<&[u8]>) -> Result<Value, Error> {
        self.load_collection(resource, r#type)
            .map(|collection| collection.to_value())
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        self.base.supports(resource, r#type)
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, Error> {
        self.base.get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.base.set_resolver(resolver);
    }
}
