//! `Symfony\Component\Routing\Loader`: the route loaders (feature
//! `config`; the YAML loader with feature `yaml`) and the PHP routing
//! configurators.
//!
//! A loader returns the `RouteCollection` it loaded as a PHP object
//! ([`RouteCollectionObject`](crate::route_collection::RouteCollectionObject)),
//! as `LoaderInterface::load()` returns `mixed`. Its errors are
//! `symfony_config::Error`s, the type of the Config loaders' errors: a
//! routing exception keeps its class name in them.
//!
//! Upstream: none

pub mod configurator;

/// `Symfony\Component\Routing\Controller\RedirectController::class`: the
/// controller of the routes that redirect.
#[cfg(feature = "config")]
pub(crate) const REDIRECT_CONTROLLER: &str =
    r"Symfony\Component\Routing\Controller\RedirectController";

#[cfg(feature = "dependency-injection")]
pub mod attribute_class_loader;
#[cfg(feature = "dependency-injection")]
pub mod attribute_directory_loader;
#[cfg(feature = "dependency-injection")]
pub mod attribute_file_loader;
#[cfg(feature = "dependency-injection")]
pub mod attribute_route_controller_loader;
#[cfg(feature = "dependency-injection")]
pub mod attribute_services_loader;
#[cfg(feature = "dependency-injection")]
pub mod delegating_loader;
#[cfg(feature = "dependency-injection")]
pub mod psr4_directory_loader;

#[cfg(feature = "config")]
pub mod closure_loader;
#[cfg(feature = "config")]
pub mod container_loader;
#[cfg(feature = "config")]
pub mod content_loader_trait;
#[cfg(feature = "config")]
pub mod directory_loader;
#[cfg(feature = "config")]
pub mod glob_file_loader;
#[cfg(feature = "config")]
pub mod object_loader;
#[cfg(feature = "config")]
pub mod php_file_loader;
#[cfg(feature = "yaml")]
pub mod yaml_file_loader;

#[cfg(feature = "dependency-injection")]
pub use attribute_class_loader::{AttributeClassLoader, AttributeClassLoaderSubclass};
#[cfg(feature = "dependency-injection")]
pub use attribute_directory_loader::AttributeDirectoryLoader;
#[cfg(feature = "dependency-injection")]
pub use attribute_file_loader::AttributeFileLoader;
#[cfg(feature = "dependency-injection")]
pub use attribute_route_controller_loader::AttributeRouteControllerLoader;
#[cfg(feature = "dependency-injection")]
pub use attribute_services_loader::AttributeServicesLoader;
#[cfg(feature = "config")]
pub use closure_loader::{ClosureLoader, RouteClosure};
#[cfg(feature = "config")]
pub use container_loader::ContainerLoader;
#[cfg(feature = "dependency-injection")]
pub use delegating_loader::DelegatingLoader;
#[cfg(feature = "config")]
pub use directory_loader::DirectoryLoader;
/// A routing exception as the `symfony_config::Error` a loader returns:
/// the same class name and message.
#[cfg(feature = "config")]
pub use errors::cfg as config_error;
#[cfg(feature = "config")]
pub(crate) use errors::*;
#[cfg(feature = "config")]
pub use glob_file_loader::GlobFileLoader;
#[cfg(feature = "config")]
pub use object_loader::{ObjectLoader, ObjectLoaderSubclass};
#[cfg(feature = "config")]
pub use php_file_loader::{PhpFile, PhpFileLoader, Returned, RouteCallable, register_port};
#[cfg(feature = "dependency-injection")]
pub use psr4_directory_loader::Psr4DirectoryLoader;
#[cfg(feature = "yaml")]
pub use yaml_file_loader::YamlFileLoader;

/// `schema/routing.schema.json`: the JSON Schema of the YAML files that
/// `YamlFileLoader` reads.
pub const YAML_SCHEMA: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/schema/routing.schema.json"
));

#[cfg(feature = "config")]
mod errors {
    use std::sync::Arc;

    use php2rs_compatibility_tools::value::Value;
    use symfony_config::{Class as ConfigClass, Error as ConfigError};

    use crate::exception::Error;
    use crate::route_collection::RouteCollectionObject;

    /// A routing exception as a `symfony_config::Error`: the same class
    /// name and message.
    #[expect(clippy::needless_pass_by_value, reason = "used as `.map_err(cfg)`")]
    pub fn cfg(error: Error) -> ConfigError {
        let name = error.class().name();
        let class = match name {
            "InvalidArgumentException" => ConfigClass::InvalidArgument,
            "RuntimeException" => ConfigClass::Runtime,
            "TypeError" => ConfigClass::TypeError,
            "Error" => ConfigClass::Error,
            _ => ConfigClass::Other {
                class: name.to_owned(),
                exception: !matches!(name, "ValueError"),
            },
        };
        ConfigError::new(class, error.message().as_bytes().to_vec())
    }

    /// `new \InvalidArgumentException($message)`.
    pub(crate) fn invalid_argument(message: impl Into<Vec<u8>>) -> ConfigError {
        ConfigError::new(ConfigClass::InvalidArgument, message)
    }

    /// `new \LogicException($message)`.
    pub(crate) fn logic(message: impl Into<Vec<u8>>) -> ConfigError {
        php_exception("LogicException", message)
    }

    /// An exception of a PHP class the Config error has no variant for.
    pub(crate) fn php_exception(class: &str, message: impl Into<Vec<u8>>) -> ConfigError {
        ConfigError::new(
            ConfigClass::Other {
                class: class.to_owned(),
                exception: true,
            },
            message,
        )
    }

    /// `new \TypeError($message)`.
    pub(crate) fn type_error(message: impl Into<Vec<u8>>) -> ConfigError {
        ConfigError::new(ConfigClass::TypeError, message)
    }

    /// A value passed where a `RouteCollection` parameter is declared:
    /// the collection, or PHP's `\TypeError`.
    pub(crate) fn collection_argument(
        value: &Value,
        function: &str,
        position: usize,
        name: &str,
    ) -> Result<Arc<RouteCollectionObject>, ConfigError> {
        RouteCollectionObject::of(value).ok_or_else(|| {
            type_error(format!(
                "{function}(): Argument #{position} (${name}) must be of type Symfony\\Component\\Routing\\RouteCollection, {} given",
                value.debug_type()
            ))
        })
    }

    /// `(string) $value` of a `string` parameter.
    pub(crate) fn string_of(
        value: &Value,
        function: &str,
        position: usize,
        name: &str,
    ) -> Result<Vec<u8>, ConfigError> {
        crate::php::string_argument(value, function, position, name)
            .map(|s| s.as_bytes().to_vec())
            .map_err(cfg)
    }
}
