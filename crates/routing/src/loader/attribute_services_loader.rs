//! Port of Symfony\Component\Routing\Loader\AttributeServicesLoader.php:
//! the routes of the classes tagged as controllers, each imported with
//! the `attribute` type (feature `attribute`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/AttributeServicesLoader.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Value;
use symfony_config::Error as ConfigError;
use symfony_config::loader::{Loader, LoaderInterface, LoaderResolverInterface};

use super::collection_argument;
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `AttributeServicesLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\AttributeServicesLoader";

/// `AttributeServicesLoader`.
pub struct AttributeServicesLoader {
    loader: Loader,
    tagged_classes: Vec<Value>,
}

impl AttributeServicesLoader {
    /// `new AttributeServicesLoader($taggedClasses)`.
    pub fn new(tagged_classes: Vec<Value>) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this: Weak<dyn LoaderInterface> = this.clone();
            Self {
                loader: Loader::new(None, this),
                tagged_classes,
            }
        })
    }

    /// `load($resource, $type)`: each tagged class imported as
    /// `attribute`.
    ///
    /// # Errors
    ///
    /// No loader for a class; the loader's errors, or a loader that does
    /// not return a `RouteCollection` (PHP's `\TypeError`).
    pub fn load_collection(&self) -> Result<RouteCollection, ConfigError> {
        let mut collection = RouteCollection::new();
        for class in &self.tagged_classes {
            let imported = self.loader.import(class, Some(b"attribute"))?;
            let imported = collection_argument(
                &imported,
                "Symfony\\Component\\Routing\\RouteCollection::addCollection",
                1,
                "collection",
            )?;
            collection.add_collection(imported.lock().clone());
        }
        Ok(collection)
    }
}

impl LoaderInterface for AttributeServicesLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, _resource: &Value, _type: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.load_collection()
            .map(|c| RouteCollectionObject::new(c).to_value())
    }

    fn supports(&self, resource: &Value, _type: Option<&[u8]>) -> bool {
        matches!(resource, Value::String(s) if s.as_bytes() == b"routing.controllers")
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.loader.get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.loader.set_resolver(resolver);
    }
}
