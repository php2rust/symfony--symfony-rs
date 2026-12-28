//! Port of Symfony\Component\Routing\Loader\Configurator\RoutingConfigurator.php:
//! what a PHP routing file's configurator callable is given.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/Configurator/RoutingConfigurator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_config::Error as ConfigError;
use symfony_config::loader::LoaderInterface;

use super::traits::add_trait::AddContext;
use super::traits::track_glob_resource;
use super::{AddTrait, CollectionConfigurator, ErrorSlot, ImportConfigurator};
use crate::loader::collection_argument;
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `RoutingConfigurator`.
#[derive(Clone)]
pub struct RoutingConfigurator {
    collection: Arc<RouteCollectionObject>,
    loader: Arc<dyn LoaderInterface>,
    path: Vec<u8>,
    file: Vec<u8>,
    env: Option<String>,
    errors: ErrorSlot,
}

impl std::fmt::Debug for RoutingConfigurator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoutingConfigurator")
            .field("path", &String::from_utf8_lossy(&self.path))
            .finish_non_exhaustive()
    }
}

impl RoutingConfigurator {
    /// `new RoutingConfigurator($collection, $loader, $path, $file,
    /// $env)`; `errors` gets what the configurators it starts meet when
    /// they are dropped. `loader` is a `PhpFileLoader` (a file loader).
    pub fn new(
        collection: Arc<RouteCollectionObject>,
        loader: Arc<dyn LoaderInterface>,
        path: &[u8],
        file: &[u8],
        env: Option<&str>,
        errors: ErrorSlot,
    ) -> Self {
        Self {
            collection,
            loader,
            path: path.to_vec(),
            file: file.to_vec(),
            env: env.map(str::to_owned),
            errors,
        }
    }

    /// `import($resource, $type, $ignoreErrors, $exclude)`: imports
    /// routes; `resource` is a `string|array`, `exclude` a pattern, a
    /// list of them, or null.
    ///
    /// # Errors
    ///
    /// The import fails, or gives something other than route collections.
    pub fn import(
        &self,
        resource: impl Into<Value>,
        r#type: Option<&str>,
        ignore_errors: bool,
        exclude: &Value,
    ) -> Result<ImportConfigurator, ConfigError> {
        let Some(file_loader) = self.loader.as_file_loader() else {
            return Err(ConfigError::new(
                symfony_config::Class::Error,
                format!("Call to undefined method {}::import()", self.loader.class()),
            ));
        };
        file_loader.set_current_dir(&php2rs_compatibility_tools::value::path::dirname(
            &self.path,
        ));
        let resource = resource.into();
        track_glob_resource(file_loader, &resource, &mut self.collection.lock())?;

        let imported = file_loader.import(
            &resource,
            r#type.map(str::as_bytes),
            ignore_errors,
            Some(&self.file),
            exclude,
        )?;

        let imported = match imported {
            Value::Array(list) => list,
            other if other.is_truthy() => {
                let route = collection_argument(
                    &other,
                    "Symfony\\Component\\Routing\\Loader\\Configurator\\ImportConfigurator::__construct",
                    2,
                    "route",
                )?;
                return Ok(ImportConfigurator::new(Arc::clone(&self.collection), route));
            }
            _ => php2rs_compatibility_tools::value::PhpArray::new(),
        };

        let mut merged_collection = RouteCollection::new();
        for sub_collection in imported.values() {
            let sub_collection = collection_argument(
                sub_collection,
                "Symfony\\Component\\Routing\\RouteCollection::addCollection",
                1,
                "collection",
            )?;
            let routes = sub_collection.lock().clone();
            merged_collection.add_collection(routes);
        }

        Ok(ImportConfigurator::new(
            Arc::clone(&self.collection),
            RouteCollectionObject::new(merged_collection),
        ))
    }

    /// `collection($name)`: starts a collection of routes whose names
    /// begin with `name`.
    ///
    /// # Errors
    ///
    /// None in practice.
    pub fn collection(&self, name: &str) -> Result<CollectionConfigurator, ConfigError> {
        CollectionConfigurator::new(
            Arc::clone(&self.collection),
            name.as_bytes().to_vec(),
            None,
            None,
            self.errors.clone(),
        )
    }

    /// `env()`: the current environment, to be able to write conditional
    /// configuration.
    pub fn env(&self) -> Option<&str> {
        self.env.as_deref()
    }

    /// `withPath($path)`: a copy whose imports are relative to `path`.
    #[must_use]
    pub fn with_path(&self, path: &str) -> Self {
        let mut clone = self.clone();
        clone.path = path.as_bytes().to_vec();
        clone.file = path.as_bytes().to_vec();
        clone
    }
}

impl AddTrait for RoutingConfigurator {
    fn add_context(&self) -> AddContext {
        AddContext {
            collection: Arc::clone(&self.collection),
            name: Vec::new(),
            prefixes: None,
            parent_configurator: None,
            create_from: None,
            errors: self.errors.clone(),
        }
    }
}
