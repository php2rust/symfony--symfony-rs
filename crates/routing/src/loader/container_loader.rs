//! Port of Symfony\Component\Routing\Loader\ContainerLoader.php: an
//! `ObjectLoader` whose objects are services of a PSR-11 container.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/ContainerLoader.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_container::ContainerInterface;
use symfony_config::Error as ConfigError;

use super::object_loader::{ObjectLoader, ObjectLoaderSubclass};
use super::php_exception;

/// `ContainerLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\ContainerLoader";

type ClassFiles = dyn Fn(&Value) -> Vec<Vec<u8>> + Send + Sync;

/// The container `ContainerLoader` gets its objects from.
pub struct Services {
    container: Arc<dyn ContainerInterface>,
    class_files: Option<Arc<ClassFiles>>,
}

/// `ContainerLoader`.
pub type ContainerLoader = ObjectLoader<Services>;

impl Services {
    /// `new ContainerLoader($container, $env)`.
    pub fn loader(
        container: Arc<dyn ContainerInterface>,
        env: Option<&str>,
    ) -> Arc<ContainerLoader> {
        ObjectLoader::new(
            Self {
                container,
                class_files: None,
            },
            env,
        )
    }

    /// As [`Services::loader`], with the PHP files of each service's
    /// class (see [`ObjectLoaderSubclass::class_files`]).
    pub fn loader_with_class_files(
        container: Arc<dyn ContainerInterface>,
        env: Option<&str>,
        class_files: impl Fn(&Value) -> Vec<Vec<u8>> + Send + Sync + 'static,
    ) -> Arc<ContainerLoader> {
        ObjectLoader::new(
            Self {
                container,
                class_files: Some(Arc::new(class_files)),
            },
            env,
        )
    }
}

impl ObjectLoaderSubclass for Services {
    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        r#type == Some(b"service") && matches!(resource, Value::String(_))
    }

    fn get_object(&self, id: &[u8]) -> Result<Value, ConfigError> {
        // A PSR-11 error carries no class name: it is reported under
        // the interface every such error implements.
        self.container.get(id).map_err(|error| {
            php_exception(
                psr_container::CONTAINER_EXCEPTION_INTERFACE,
                error.to_string(),
            )
        })
    }

    fn class_files(&self, object: &Value) -> Vec<Vec<u8>> {
        self.class_files
            .as_ref()
            .map_or_else(Vec::new, |f| f(object))
    }
}
