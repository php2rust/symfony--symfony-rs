//! The constructors of the run-time classes `FrameworkBundle`'s routing
//! services use (`Resources/config/routing.php`), for a container's class
//! registry: the request context (`RequestContext::fromUri()`) and its
//! resetter, the loader resolver and the route loaders, the delegating
//! loader and the router. Each service is a PHP object wrapping the Rust
//! port: [`LoaderObject`], [`LoaderResolverObject`],
//! [`RequestContextObject`], [`RouterObject`].
//!
//! The attribute loaders (`routing.loader.attribute*`, `psr4`) read PHP
//! classes through reflection, which is not ported: their services are
//! loaders with upstream's `supports()`, whose `load()` refuses. A kernel
//! with routes in attributes cannot be loaded.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::file_locator_object::FileLocatorObject;
use symfony_config::loader::{
    LoaderInterface, LoaderObject, LoaderResolver, LoaderResolverInterface, LoaderResolverObject,
};
use symfony_config::{Class as ConfigClass, Error as ConfigError};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::parameter_bag::container_bag_object::ContainerBagObject;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{Error, ErrorKind};
use symfony_routing::loader::{
    ContainerLoader, DirectoryLoader, GlobFileLoader, PhpFileLoader, YamlFileLoader,
};
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::{self, RequestContextObject};

use super::request_context_resetter::{self, RequestContextResetter};
use super::router::{self, RouterContainer};
use super::router_object::RouterObject;
use super::{Router, delegating_loader};

/// The argument at `position` or named `name`.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

fn string(arguments: &PhpArray, position: i64, name: &str) -> Option<String> {
    argument(arguments, position, name)
        .filter(|v| !v.is_null())
        .and_then(|v| v.to_php_string())
        .map(|s| s.to_string_lossy().into_owned())
}

fn int(arguments: &PhpArray, position: i64, name: &str, default: i64) -> i64 {
    argument(arguments, position, name).map_or(default, |v| php_value::ops::to_int(&v))
}

fn type_error(class: &str, position: i64, name: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {expected}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

/// A `FileLocatorInterface $locator` argument.
fn locator(
    arguments: &PhpArray,
    class: &str,
) -> symfony_dependency_injection::Result<Arc<dyn FileLocatorInterface>> {
    let value = argument(arguments, 0, "locator").unwrap_or_default();
    FileLocatorObject::of(&value).ok_or_else(|| {
        type_error(
            class,
            0,
            "locator",
            "Symfony\\Component\\Config\\FileLocatorInterface",
            &value,
        )
    })
}

/// Registers `constructor` for `class`, keeping the metadata the
/// registry has.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    _interfaces: &[&str],
    constructor: impl Fn(&PhpArray) -> symfony_dependency_injection::Result<Value>
    + Send
    + Sync
    + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

const LOADER_INTERFACE: &str = "Symfony\\Component\\Config\\Loader\\LoaderInterface";

/// `new $class($locator, $env)` of a file loader.
type NewFileLoader = fn(Arc<dyn FileLocatorInterface>, Option<&str>) -> Arc<dyn LoaderInterface>;

/// A file loader class built from `($locator, $env)`.
fn add_file_loader(registry: &mut ClassRegistry, class: &'static str, new: NewFileLoader) {
    add(registry, class, &[LOADER_INTERFACE], move |arguments| {
        let locator = locator(arguments, class)?;
        let env = string(arguments, 1, "env");
        Ok(LoaderObject::value(new(locator, env.as_deref())))
    });
}

/// `new RequestContext(...)` and `RequestContext::fromUri(...)`.
fn register_request_context(registry: &mut ClassRegistry) {
    let class = request_context_object::CLASS;
    let mut metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(|arguments| {
            let parameters = match argument(arguments, 8, "parameters") {
                Some(Value::Array(parameters)) => Some(parameters),
                _ => None,
            };
            Ok(RequestContextObject::value(RequestContext::new(
                string(arguments, 0, "baseUrl").unwrap_or_default(),
                string(arguments, 1, "method").unwrap_or_else(|| "GET".to_owned()),
                string(arguments, 2, "host").unwrap_or_else(|| "localhost".to_owned()),
                string(arguments, 3, "scheme").unwrap_or_else(|| "http".to_owned()),
                int(arguments, 4, "httpPort", 80),
                int(arguments, 5, "httpsPort", 443),
                string(arguments, 6, "path").unwrap_or_else(|| "/".to_owned()),
                string(arguments, 7, "queryString").unwrap_or_default(),
                parameters,
            )))
        });
    let from_uri = |arguments: &PhpArray| {
        Ok(RequestContextObject::value(RequestContext::from_uri(
            string(arguments, 0, "uri").unwrap_or_default().as_bytes(),
            string(arguments, 1, "host")
                .unwrap_or_else(|| "localhost".to_owned())
                .as_bytes(),
            string(arguments, 2, "scheme")
                .unwrap_or_else(|| "http".to_owned())
                .as_bytes(),
            int(arguments, 3, "httpPort", 80),
            int(arguments, 4, "httpsPort", 443),
        )))
    };
    let implementation = MethodMetadata::default()
        .with_implementation(from_uri)
        .implementation;
    match metadata
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case("fromUri"))
    {
        Some(method) => method.implementation = implementation,
        None => metadata.methods.push(
            MethodMetadata::public("fromUri")
                .with_static(true)
                .with_return_type("Symfony\\Component\\Routing\\RequestContext")
                .with_implementation(from_uri),
        ),
    }
    registry.add_class(metadata);
}

/// A loader whose class reads PHP classes through reflection: upstream's
/// `supports()`, a `load()` that refuses.
struct ReflectionLoader {
    class: &'static str,
    supports: fn(&Self, &Value, Option<&[u8]>) -> bool,
    locator: Option<Arc<dyn FileLocatorInterface>>,
}

impl LoaderInterface for ReflectionLoader {
    fn class(&self) -> &str {
        self.class
    }

    fn load(&self, _resource: &Value, _type: Option<&[u8]>) -> Result<Value, ConfigError> {
        Err(ConfigError::new(
            ConfigClass::Other {
                class: "LogicException".to_owned(),
                exception: true,
            },
            format!(
                "{}::load() reads PHP classes through reflection, which the Rust port does not have.",
                self.class
            ),
        ))
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        (self.supports)(self, resource, r#type)
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        Err(ConfigError::new(
            ConfigClass::Error,
            format!("{}::getResolver() is not available", self.class),
        ))
    }

    fn set_resolver(&self, _resolver: Arc<dyn LoaderResolverInterface>) {}
}

/// `AttributeClassLoader::supports()`.
fn class_supports(_: &ReflectionLoader, resource: &Value, r#type: Option<&[u8]>) -> bool {
    let Value::String(resource) = resource else {
        return false;
    };
    let is_name_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x7f;
    let segments_ok = resource
        .as_bytes()
        .split(|&b| b == b'\\')
        .enumerate()
        .all(|(i, segment)| {
            (i == 0 && segment.is_empty())
                || segment
                    .first()
                    .is_some_and(|&b| !b.is_ascii_digit() && is_name_byte(b))
                    && segment.iter().all(|&b| is_name_byte(b))
        });
    !resource.as_bytes().is_empty()
        && segments_ok
        && r#type.is_none_or(|t| t.is_empty() || t == b"attribute")
}

/// `AttributeFileLoader::supports()`.
fn file_supports(_: &ReflectionLoader, resource: &Value, r#type: Option<&[u8]>) -> bool {
    let Value::String(resource) = resource else {
        return false;
    };
    php_value::path::pathinfo_extension(resource.as_bytes()) == b"php"
        && r#type.is_none_or(|t| t.is_empty() || t == b"attribute")
}

/// `AttributeDirectoryLoader::supports()`.
fn directory_supports(loader: &ReflectionLoader, resource: &Value, r#type: Option<&[u8]>) -> bool {
    let Value::String(resource) = resource else {
        return false;
    };
    match r#type {
        Some(b"attribute") => return true,
        Some(t) if !t.is_empty() => return false,
        _ => {}
    }
    loader.locator.as_ref().is_some_and(|locator| {
        locator
            .locate(resource.as_bytes(), None, true)
            .ok()
            .and_then(|located| match located {
                symfony_config::Located::Path(path) => Some(path),
                symfony_config::Located::Paths(paths) => paths.into_iter().next(),
            })
            .is_some_and(|path| symfony_finder::fs::is_dir(&path))
    })
}

/// `AttributeServicesLoader::supports()`.
fn services_supports(_: &ReflectionLoader, resource: &Value, _: Option<&[u8]>) -> bool {
    matches!(resource, Value::String(s) if s.as_bytes() == b"routing.controllers")
}

/// `Psr4DirectoryLoader::supports()`.
fn psr4_supports(_: &ReflectionLoader, resource: &Value, r#type: Option<&[u8]>) -> bool {
    r#type == Some(b"attribute".as_slice())
        && matches!(resource, Value::Array(a)
            if a.get(&Key::from("path")).is_some_and(|v| !v.is_null())
                && a.get(&Key::from("namespace")).is_some_and(|v| !v.is_null()))
}

fn add_reflection_loader(
    registry: &mut ClassRegistry,
    class: &'static str,
    supports: fn(&ReflectionLoader, &Value, Option<&[u8]>) -> bool,
    with_locator: bool,
) {
    add(registry, class, &[LOADER_INTERFACE], move |arguments| {
        let locator = if with_locator {
            Some(locator(arguments, class)?)
        } else {
            None
        };
        Ok(LoaderObject::value(Arc::new(ReflectionLoader {
            class,
            supports,
            locator,
        })))
    });
}

/// The container a router is given: a Symfony container, a service
/// locator, or another object with `get()` and `has()`.
fn router_container(value: &Value) -> Option<RouterContainer> {
    if let Some(container) = symfony_dependency_injection::container_builder::container_of(value) {
        let container: Arc<dyn ContainerInterface> = container;
        return Some(RouterContainer::Symfony(container));
    }
    psr_container(value).map(RouterContainer::Psr)
}

/// A PSR-11 container: a service locator, a `ContainerBag`, or another
/// object with `get()` and `has()`.
fn psr_container(value: &Value) -> Option<Arc<dyn psr_container::ContainerInterface>> {
    let Value::Object(object) = value else {
        return None;
    };
    let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
    let any = match any.downcast::<ServiceLocator>() {
        Ok(locator) => return Some(locator),
        Err(any) => any,
    };
    if let Ok(bag) = any.downcast::<ContainerBagObject>() {
        return Some(bag);
    }
    Some(Arc::new(ObjectContainer(object.clone())))
}

/// An object's `get()` and `has()` as a PSR-11 container.
struct ObjectContainer(php_value::value::Object);

#[derive(Debug)]
struct ObjectError(php_value::value::Thrown);

impl std::fmt::Display for ObjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.message.to_string_lossy())
    }
}

impl std::error::Error for ObjectError {}

impl psr_container::ContainerInterface for ObjectContainer {
    fn get(&self, id: &[u8]) -> Result<Value, psr_container::Throwable> {
        self.0
            .call_method("get", &[Value::string(id.to_vec())])
            .unwrap_or_else(|| {
                Err(php_value::value::Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::get()", self.0.class()),
                    0,
                ))
            })
            .map_err(|e| Arc::new(ObjectError(e)) as _)
    }

    fn has(&self, id: &[u8]) -> bool {
        self.0
            .call_method("has", &[Value::string(id.to_vec())])
            .and_then(Result::ok)
            .is_some_and(|v| v.is_truthy())
    }
}

/// `new Router($container, $resource, $options, $context, $parameters,
/// $logger, $defaultLocale)`.
fn new_router(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let container_value = argument(arguments, 0, "container").unwrap_or_default();
    let Some(container) = router_container(&container_value) else {
        return Err(type_error(
            router::CLASS,
            0,
            "container",
            "Psr\\Container\\ContainerInterface",
            &container_value,
        ));
    };
    let resource = argument(arguments, 1, "resource").unwrap_or_default();
    let options = match argument(arguments, 2, "options") {
        Some(Value::Array(options)) => options,
        _ => PhpArray::new(),
    };
    let context_object = argument(arguments, 3, "context")
        .as_ref()
        .and_then(RequestContextObject::of);
    let context = context_object.as_ref().map(|context| context.get());
    let parameters = argument(arguments, 4, "parameters")
        .filter(|v| !v.is_null())
        .as_ref()
        .and_then(psr_container);
    let logger = argument(arguments, 5, "logger")
        .as_ref()
        .and_then(symfony_dependency_injection::logger_object::logger_of);
    let default_locale = string(arguments, 6, "defaultLocale").map(PhpString::from);
    let router = Router::new(
        container,
        resource,
        &options,
        context,
        parameters,
        logger,
        default_locale,
    )
    .map_err(|e| {
        Error::new(
            ErrorKind::Other(e.class().to_owned()),
            String::from_utf8_lossy(e.message()).into_owned(),
        )
    })?;
    Ok(match context_object {
        Some(context) => RouterObject::with_context(router, context),
        None => RouterObject::value(router),
    })
}

/// Registers the constructors of the routing services' classes.
#[expect(clippy::too_many_lines, reason = "one registration per class")]
pub fn register_classes(registry: &mut ClassRegistry) {
    register_request_context(registry);
    add(registry, request_context_resetter::CLASS, &[], |_| {
        Ok(Value::new_object(RequestContextResetter::default()))
    });
    add(
        registry,
        symfony_config::loader::loader_resolver_object::LOADER_RESOLVER,
        &[symfony_config::loader::loader_resolver_object::LOADER_RESOLVER_INTERFACE],
        |arguments| {
            let loaders = match argument(arguments, 0, "loaders") {
                Some(Value::Array(loaders)) => {
                    loaders.values().filter_map(LoaderObject::of).collect()
                }
                _ => Vec::new(),
            };
            Ok(LoaderResolverObject::value(LoaderResolver::new(loaders)))
        },
    );
    add_file_loader(
        registry,
        "Symfony\\Component\\Routing\\Loader\\YamlFileLoader",
        |l, e| YamlFileLoader::new(l, e),
    );
    add_file_loader(
        registry,
        "Symfony\\Component\\Routing\\Loader\\PhpFileLoader",
        |l, e| PhpFileLoader::new(l, e),
    );
    add_file_loader(
        registry,
        "Symfony\\Component\\Routing\\Loader\\GlobFileLoader",
        |l, e| GlobFileLoader::new(l, e),
    );
    add_file_loader(
        registry,
        "Symfony\\Component\\Routing\\Loader\\DirectoryLoader",
        |l, e| DirectoryLoader::new(l, e),
    );
    let container_loader = "Symfony\\Component\\Routing\\Loader\\ContainerLoader";
    add(
        registry,
        container_loader,
        &[LOADER_INTERFACE],
        move |arguments| {
            let value = argument(arguments, 0, "container").unwrap_or_default();
            let Some(container) = psr_container(&value) else {
                return Err(type_error(
                    container_loader,
                    0,
                    "container",
                    "Psr\\Container\\ContainerInterface",
                    &value,
                ));
            };
            let env = string(arguments, 1, "env");
            let loader: Arc<ContainerLoader> =
                symfony_routing::loader::container_loader::Services::loader(
                    container,
                    env.as_deref(),
                );
            Ok(LoaderObject::value(loader))
        },
    );
    add_reflection_loader(
        registry,
        "Symfony\\Bundle\\FrameworkBundle\\Routing\\AttributeRouteControllerLoader",
        class_supports,
        false,
    );
    add_reflection_loader(
        registry,
        "Symfony\\Component\\Routing\\Loader\\AttributeServicesLoader",
        services_supports,
        false,
    );
    add_reflection_loader(
        registry,
        "Symfony\\Component\\Routing\\Loader\\AttributeDirectoryLoader",
        directory_supports,
        true,
    );
    add_reflection_loader(
        registry,
        "Symfony\\Component\\Routing\\Loader\\AttributeFileLoader",
        file_supports,
        true,
    );
    add_reflection_loader(
        registry,
        "Symfony\\Component\\Routing\\Loader\\Psr4DirectoryLoader",
        psr4_supports,
        true,
    );
    add(
        registry,
        delegating_loader::CLASS,
        &[LOADER_INTERFACE],
        |arguments| {
            let value = argument(arguments, 0, "resolver").unwrap_or_default();
            let Some(resolver) = LoaderResolverObject::of(&value) else {
                return Err(type_error(
                    delegating_loader::CLASS,
                    0,
                    "resolver",
                    "Symfony\\Component\\Config\\Loader\\LoaderResolverInterface",
                    &value,
                ));
            };
            let array = |position, name| match argument(arguments, position, name) {
                Some(Value::Array(a)) => a,
                _ => PhpArray::new(),
            };
            Ok(LoaderObject::value(super::DelegatingLoader::new(
                resolver,
                array(1, "defaultOptions"),
                array(2, "defaultRequirements"),
            )))
        },
    );
    add(registry, router::CLASS, &[], new_router);
}
