//! The constructors of the run-time classes that `RouterBundle`'s
//! services use (`Resources/config/routing.php`), for a container's class
//! registry: the request context (`RequestContext::fromUri()`) and its
//! resetter, the loader resolver and the route loaders, the delegating
//! loader, the router and the expression language provider of route
//! conditions (`router.expression_language_provider`). Each service is a PHP object wrapping the Rust
//! port: [`LoaderObject`], [`LoaderResolverObject`],
//! [`RequestContextObject`], [`RouterObject`].
//!
//! The attribute loaders (`routing.loader.attribute*`, `psr4`) read PHP
//! classes from the class registry of the container that creates them
//! (`current_class_registry()`), as PHP reflects them.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::file_locator_object::FileLocatorObject;
use symfony_config::loader::loader_resolver_object::LOADER_RESOLVER_INTERFACE;
use symfony_config::loader::{
    LoaderInterface, LoaderObject, LoaderResolver, LoaderResolverInterface, LoaderResolverObject,
};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, current_class_registry,
};
use symfony_dependency_injection::compiler::Pass;
use symfony_dependency_injection::loader::to_config_error;
use symfony_dependency_injection::parameter_bag::container_bag_object::ContainerBagObject;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::{Error, ErrorKind, object};

use super::localized_routes_pass::LocalizedRoutesPass;
use super::request_context_resetter::{self, RequestContextResetter};
use super::router::{self, Router, RouterContainer};
use super::router_object::RouterObject;
use crate::attribute::{AsRouteLoader, AsRoutingConditionService};
use crate::expression_language_provider::{self, ExpressionLanguageProvider};
use crate::loader::attribute_route_controller_loader::{self, AttributeRouteControllerLoader};
use crate::loader::delegating_loader::{self, DelegatingLoader, Processor};
use crate::loader::{
    AttributeClassLoader, AttributeDirectoryLoader, AttributeFileLoader, AttributeServicesLoader,
    ContainerLoader, DirectoryLoader, GlobFileLoader, PhpFileLoader, Psr4DirectoryLoader,
    YamlFileLoader,
};
use crate::request_context::RequestContext;
use crate::request_context_object::{self, RequestContextObject};
use crate::route;
use crate::route_collection::{ROUTE_COLLECTION_CLASS, RouteCollection, RouteCollectionObject};
use crate::route_object::RouteObject;
use crate::router_cache_warmer::{self, RouterCacheWarmer};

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
    argument(arguments, position, name).map_or(default, |v| {
        php2rs_compatibility_tools::value::ops::to_int(&v)
    })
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

/// A `LoaderResolverInterface $resolver` argument.
fn resolver(
    arguments: &PhpArray,
    class: &str,
) -> symfony_dependency_injection::Result<Arc<dyn LoaderResolverInterface>> {
    let value = argument(arguments, 0, "resolver").unwrap_or_default();
    LoaderResolverObject::of(&value)
        .ok_or_else(|| type_error(class, 0, "resolver", LOADER_RESOLVER_INTERFACE, &value))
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

/// The `AttributeRouteControllerLoader` the attribute file and directory
/// loaders read classes with.
type ControllerLoader = AttributeClassLoader<AttributeRouteControllerLoader>;

/// The class registry of the container that creates the service: what
/// PHP reflects.
fn classes() -> Arc<ClassRegistry> {
    current_class_registry().unwrap_or_default()
}

/// A `AttributeClassLoader $loader` argument.
fn class_loader(
    arguments: &PhpArray,
    class: &str,
) -> symfony_dependency_injection::Result<Arc<ControllerLoader>> {
    let value = argument(arguments, 1, "loader").unwrap_or_default();
    LoaderObject::of(&value)
        .and_then(LoaderInterface::into_any)
        .and_then(|loader| loader.downcast::<ControllerLoader>().ok())
        .ok_or_else(|| {
            type_error(
                class,
                1,
                "loader",
                crate::loader::attribute_class_loader::CLASS,
                &value,
            )
        })
}

/// The attribute loaders (`routing.loader.attribute*`, `psr4`).
fn register_attribute_loaders(registry: &mut ClassRegistry) {
    add(
        registry,
        attribute_route_controller_loader::CLASS,
        &[LOADER_INTERFACE],
        |arguments| {
            let env = string(arguments, 0, "env");
            let loader = AttributeRouteControllerLoader::new(env.as_deref(), classes());
            Ok(LoaderObject::value(loader))
        },
    );
    add(
        registry,
        "Symfony\\Component\\Routing\\Loader\\AttributeServicesLoader",
        &[LOADER_INTERFACE],
        |arguments| {
            let tagged = match argument(arguments, 0, "taggedClasses") {
                Some(Value::Array(classes)) => classes.values().cloned().collect(),
                _ => Vec::new(),
            };
            Ok(LoaderObject::value(AttributeServicesLoader::new(tagged)))
        },
    );
    let directory = "Symfony\\Component\\Routing\\Loader\\AttributeDirectoryLoader";
    add(registry, directory, &[LOADER_INTERFACE], move |arguments| {
        let locator = locator(arguments, directory)?;
        let loader = class_loader(arguments, directory)?;
        Ok(LoaderObject::value(AttributeDirectoryLoader::new(
            locator, loader,
        )))
    });
    let file = "Symfony\\Component\\Routing\\Loader\\AttributeFileLoader";
    add(registry, file, &[LOADER_INTERFACE], move |arguments| {
        let locator = locator(arguments, file)?;
        let loader = class_loader(arguments, file)?;
        Ok(LoaderObject::value(AttributeFileLoader::new(
            locator, loader,
        )))
    });
    let psr4 = "Symfony\\Component\\Routing\\Loader\\Psr4DirectoryLoader";
    add(registry, psr4, &[LOADER_INTERFACE], move |arguments| {
        let locator = locator(arguments, psr4)?;
        Ok(LoaderObject::value(Psr4DirectoryLoader::new(
            locator,
            classes(),
        )))
    });
}

fn router_container(value: &Value) -> Option<RouterContainer> {
    if let Some(container) =
        symfony_dependency_injection::container_builder::container_handle_of(value)
    {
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
struct ObjectContainer(php2rs_compatibility_tools::value::value::Object);

#[derive(Debug)]
struct ObjectError(php2rs_compatibility_tools::value::value::Thrown);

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
                Err(php2rs_compatibility_tools::value::value::Thrown::new(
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

/// `iterable $processors`: an iterator of the container is read each time
/// that the loader calls its processors.
fn processors(value: &Value) -> Vec<Processor> {
    if value.is_null() || value.as_array().is_some_and(PhpArray::is_empty) {
        return Vec::new();
    }
    let processors = value.clone();
    vec![Arc::new(move |routes| {
        let routes = [routes.to_value()];
        let called: std::result::Result<(), Error> =
            if let Some(processors) = object::downcast::<RewindableGenerator>(&processors) {
                processors
                    .get_iterator()
                    .try_for_each(|entry| call(&entry?.1, &routes))
            } else {
                processors
                    .as_array()
                    .into_iter()
                    .flat_map(PhpArray::values)
                    .try_for_each(|processor| call(processor, &routes))
            };
        called.map_err(|error| to_config_error(&error))
    })]
}

/// `$processor(...$arguments)`.
fn call(processor: &Value, arguments: &[Value]) -> symfony_dependency_injection::Result<()> {
    call_method(processor, "__invoke", arguments).map(drop)
}

/// Registers the constructors of the routing services' classes.
pub fn register_classes(registry: &mut ClassRegistry) {
    register_request_context(registry);
    add(registry, route::CLASS, &[], |arguments| {
        let list = || Value::Array(PhpArray::new());
        let given = [
            ("path", Value::Null),
            ("defaults", list()),
            ("requirements", list()),
            ("options", list()),
            ("host", Value::Null),
            ("schemes", list()),
            ("methods", list()),
            ("condition", Value::Null),
        ];
        let given: Vec<Value> = given
            .into_iter()
            .zip(0..)
            .map(|((name, default), i)| argument(arguments, i, name).unwrap_or(default))
            .collect();
        RouteObject::construct(&given).map_err(|thrown| Error::from_thrown(&thrown))
    });
    add(
        registry,
        ROUTE_COLLECTION_CLASS,
        &["IteratorAggregate", "Countable"],
        |_| Ok(RouteCollectionObject::new(RouteCollection::new()).to_value()),
    );
    add(registry, request_context_resetter::CLASS, &[], |_| {
        Ok(Value::new_object(RequestContextResetter::default()))
    });
    register_loaders(registry);
    add(registry, router::CLASS, &[], new_router);
    register_condition_classes(registry);
    register_attributes(registry);
    // the packages that the bundle looks for
    declare(
        registry,
        "Symfony\\Component\\ExpressionLanguage\\ExpressionLanguage",
    );
    #[cfg(feature = "console")]
    declare(registry, "Symfony\\Component\\Console\\Application");
    add(registry, router_cache_warmer::CLASS, &[], |arguments| {
        Ok(Value::new_object(RouterCacheWarmer::new(
            argument(arguments, 0, "container").unwrap_or_default(),
        )))
    });
    add(registry, LocalizedRoutesPass::CLASS, &[], |_| {
        Ok(Pass::new(LocalizedRoutesPass::new()).to_value())
    });
    #[cfg(feature = "console")]
    crate::router_match_command::register_classes(registry);
}

/// Registers the constructors of the loaders and of their resolver.
fn register_loaders(registry: &mut ClassRegistry) {
    add(
        registry,
        symfony_config::loader::loader_resolver_object::LOADER_RESOLVER,
        &[symfony_config::loader::loader_resolver_object::LOADER_RESOLVER_INTERFACE],
        |arguments| {
            let resolver = LoaderResolverObject::value(LoaderResolver::new(Vec::new()));
            if let Some(Value::Array(loaders)) = argument(arguments, 0, "loaders") {
                for loader in loaders.values() {
                    call_method(&resolver, "addLoader", std::slice::from_ref(loader))?;
                }
            }
            Ok(resolver)
        },
    );
    add(
        registry,
        symfony_config::loader::delegating_loader::CLASS,
        &[LOADER_INTERFACE],
        |arguments| {
            let resolver = resolver(arguments, symfony_config::loader::delegating_loader::CLASS)?;
            let loader = symfony_config::loader::DelegatingLoader::new(resolver);
            Ok(LoaderObject::value(loader))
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
                crate::loader::container_loader::Services::loader(container, env.as_deref());
            Ok(LoaderObject::value(loader))
        },
    );
    register_attribute_loaders(registry);
    add(
        registry,
        delegating_loader::CLASS,
        &[LOADER_INTERFACE],
        |arguments| {
            let resolver = resolver(arguments, delegating_loader::CLASS)?;
            let array = |position, name| match argument(arguments, position, name) {
                Some(Value::Array(a)) => a,
                _ => PhpArray::new(),
            };
            Ok(LoaderObject::value(DelegatingLoader::new(
                resolver,
                array(1, "defaultOptions"),
                array(2, "defaultRequirements"),
                processors(&argument(arguments, 3, "processors").unwrap_or_default()),
            )))
        },
    );
}

/// Declares an installed class, which `class_exists()` finds.
fn declare(registry: &mut ClassRegistry, class: &str) {
    if registry.class(class).is_none() {
        registry.add_class(ClassMetadata::class(class));
    }
}

/// The attributes that `RouterBundle` autoconfigures.
fn register_attributes(registry: &mut ClassRegistry) {
    add(registry, AsRouteLoader::CLASS, &[], |_| {
        Ok(Value::new_object(GenericObject::new(
            AsRouteLoader::CLASS,
            PhpArray::new(),
        )))
    });
    add(
        registry,
        AsRoutingConditionService::CLASS,
        &[],
        |arguments| {
            let attribute = AsRoutingConditionService {
                alias: string(arguments, 0, "alias"),
                priority: int(arguments, 1, "priority", 0),
            };
            Ok(Value::new_object(GenericObject::new(
                AsRoutingConditionService::CLASS,
                attribute.to_vars(),
            )))
        },
    );
}

/// The classes of route conditions: the expression language provider of
/// `router.expression_language_provider`.
fn register_condition_classes(registry: &mut ClassRegistry) {
    add(
        registry,
        expression_language_provider::CLASS,
        &[],
        new_expression_language_provider,
    );
}

/// `new ExpressionLanguageProvider($functions)`.
fn new_expression_language_provider(
    arguments: &PhpArray,
) -> symfony_dependency_injection::Result<Value> {
    let value = argument(arguments, 0, "functions").unwrap_or_default();
    let locator = match &value {
        Value::Object(object) => {
            let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
            any.downcast::<ServiceLocator>().ok()
        }
        _ => None,
    };
    let Some(locator) = locator else {
        return Err(type_error(
            expression_language_provider::CLASS,
            0,
            "functions",
            "Symfony\\Contracts\\Service\\ServiceProviderInterface",
            &value,
        ));
    };
    Ok(ExpressionLanguageProvider::new(locator).into_value())
}
