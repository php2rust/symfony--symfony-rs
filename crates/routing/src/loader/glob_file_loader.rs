//! Port of Symfony\Component\Routing\Loader\GlobFileLoader.php: imports
//! every file a glob pattern matches.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/GlobFileLoader.php

use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::Value;
use symfony_config::Error as ConfigError;
use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::loader::{FileLoader, GlobResult, LoaderInterface, LoaderResolverInterface};

use super::{collection_argument, string_of};
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `GlobFileLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\GlobFileLoader";

/// `GlobFileLoader`.
pub struct GlobFileLoader {
    file: FileLoader,
}

impl GlobFileLoader {
    /// `new GlobFileLoader($locator, $env)`.
    pub fn new(locator: Arc<dyn FileLocatorInterface>, env: Option<&str>) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this: Weak<dyn LoaderInterface> = this.clone();
            Self {
                file: FileLoader::new(locator, env.map(str::as_bytes), this),
            }
        })
    }

    /// `load($resource)`: the routes of every file the pattern matches.
    ///
    /// # Errors
    ///
    /// The pattern's directory is not found, or an import fails.
    pub fn load_collection(
        &self,
        resource: &Value,
    ) -> Result<Arc<RouteCollectionObject>, ConfigError> {
        let pattern = string_of(
            resource,
            "Symfony\\Component\\Config\\Loader\\FileLoader::glob",
            1,
            "pattern",
        )?;
        let mut collection = RouteCollection::new();
        let (paths, glob_resource) = self.file.glob(
            &pattern,
            false,
            false,
            false,
            php2rs_compatibility_tools::value::PhpArray::new(),
        )?;
        for path in paths {
            let imported =
                self.file
                    .import(&Value::string(path), None, false, None, &Value::Null)?;
            let imported = collection_argument(
                &imported,
                "Symfony\\Component\\Routing\\RouteCollection::addCollection",
                1,
                "collection",
            )?;
            let routes = imported.lock().clone();
            collection.add_collection(routes);
        }
        match glob_resource {
            GlobResult::Glob(resource) => collection.add_resource(Arc::new(resource)),
            GlobResult::Existence(resources) => {
                for resource in resources {
                    collection.add_resource(Arc::new(resource));
                }
            }
        }
        Ok(RouteCollectionObject::new(collection))
    }
}

impl LoaderInterface for GlobFileLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, _type: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.load_collection(resource).map(|c| c.to_value())
    }

    fn supports(&self, _resource: &Value, r#type: Option<&[u8]>) -> bool {
        r#type == Some(b"glob")
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.file.loader().get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.file.loader().set_resolver(resolver);
    }

    fn as_file_loader(&self) -> Option<&FileLoader> {
        Some(&self.file)
    }
}
