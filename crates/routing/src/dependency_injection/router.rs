//! Port of Symfony\Component\Routing\DependencyInjection\Router.php: the router
//! of `RouterBundle`. It loads its routes with the
//! container's `routing.loader`, resolves the `%parameter%` placeholders
//! in them from the container's parameters, and writes its matcher and
//! generator when the cache is warmed up.
//!
//! The parent `Router`'s `getMatcher()` and `getGenerator()` call
//! `getRouteCollection()`, which this class overrides: here the override
//! is the base router's [`CollectionLoaded`] hook, so every caller goes
//! through it. As upstream's base router does without its cache files,
//! `warmUp()` builds the matcher and the generator in memory (the
//! routing crate does not write PHP files).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing DependencyInjection/Router.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use psr_log::LoggerInterface;
use symfony_config::loader::{LoaderInterface, LoaderObject, LoaderResolverInterface};
use symfony_config::resource::{FileExistenceResource, FileResource};
use symfony_config::{Class as ConfigClass, Error as ConfigError};
use symfony_dependency_injection::Error as DiError;
use symfony_dependency_injection::config::ContainerParametersResource;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::exception::ErrorKind;

use crate::exception::{Class, Error as RoutingError};
use crate::redirectable_compiled_url_matcher::{
    CLASS as REDIRECTABLE_COMPILED_URL_MATCHER, RedirectableCompiledUrlMatcher,
};
use crate::request_context::RequestContext;
use crate::route_collection::RouteCollectionObject;
use crate::router::{CollectionLoaded, RouterError, RouterMatcher};
use crate::url_generator::ReferenceType;

/// `Symfony\Component\Routing\DependencyInjection\Router`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\DependencyInjection\\Router";

/// `Symfony\Component\DependencyInjection\ContainerInterface`.
const SYMFONY_CONTAINER_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\ContainerInterface";

/// The router's `$container`: a Symfony container (it then also gives
/// the parameters), or another PSR-11 container.
#[derive(Clone)]
pub enum RouterContainer {
    /// A `Symfony\Component\DependencyInjection\ContainerInterface`.
    Symfony(Arc<dyn ContainerInterface>),
    /// Any other `Psr\Container\ContainerInterface`.
    Psr(Arc<dyn psr_container::ContainerInterface>),
}

impl std::fmt::Debug for RouterContainer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Symfony(_) => "RouterContainer::Symfony",
            Self::Psr(_) => "RouterContainer::Psr",
        })
    }
}

/// A PHP exception as the router returns it: its class and message.
fn php_exception(class: &str, message: impl Into<Vec<u8>>) -> RouterError {
    RouterError::Config(ConfigError::new(
        ConfigClass::Other {
            class: class.to_owned(),
            exception: true,
        },
        message,
    ))
}

fn di_error(error: &DiError) -> RouterError {
    php_exception(&error.class(), error.message())
}

/// A PSR-11 container's error: the `DependencyInjection` exception it
/// carries, or a `Psr\Container\ContainerExceptionInterface`.
fn psr_error(error: &psr_container::Throwable) -> RouterError {
    error.downcast_ref::<DiError>().map_or_else(
        || {
            php_exception(
                "Psr\\Container\\ContainerExceptionInterface",
                error.to_string(),
            )
        },
        di_error,
    )
}

fn is_parameter_not_found(error: &RouterError) -> bool {
    error.class() == ErrorKind::ParameterNotFound.class()
}

impl RouterContainer {
    /// `$container->get($id)`.
    fn get(&self, id: &str) -> Result<Value, RouterError> {
        match self {
            Self::Symfony(container) => container
                .get(id, InvalidBehavior::Exception)
                .map(Option::unwrap_or_default)
                .map_err(|e| di_error(&e)),
            Self::Psr(container) => container.get(id.as_bytes()).map_err(|e| psr_error(&e)),
        }
    }
}

/// `$this->paramFetcher`: `$parameters->get(...)` or
/// `$container->getParameter(...)`.
#[derive(Clone)]
enum ParamFetcher {
    Get(Arc<dyn psr_container::ContainerInterface>),
    GetParameter(Arc<dyn ContainerInterface>),
}

impl ParamFetcher {
    fn fetch(&self, name: &[u8]) -> Result<Value, RouterError> {
        match self {
            Self::Get(parameters) => parameters.get(name).map_err(|e| psr_error(&e)),
            Self::GetParameter(container) => container
                .get_parameter(&String::from_utf8_lossy(name))
                .map_err(|e| di_error(&e)),
        }
    }
}

/// The state `getRouteCollection()` keeps beside the parent's.
struct Resolver {
    param_fetcher: ParamFetcher,
    collected_parameters: Mutex<PhpArray>,
}

/// `$container->get('routing.loader')`, called when the parent router
/// loads its routes.
struct RoutingLoader {
    container: RouterContainer,
    resolver: Mutex<Option<Arc<dyn LoaderResolverInterface>>>,
}

fn config_error(error: &RouterError) -> ConfigError {
    match error {
        RouterError::Config(e) => e.clone(),
        RouterError::Routing(e) => crate::loader::config_error(e.clone()),
    }
}

impl LoaderInterface for RoutingLoader {
    fn class(&self) -> &str {
        symfony_config::loader::loader_object::LOADER_INTERFACE
    }

    fn load(&self, resource: &Value, r#type: Option<&[u8]>) -> Result<Value, ConfigError> {
        let loader = self
            .container
            .get("routing.loader")
            .map_err(|e| config_error(&e))?;
        if let Some(loader) = LoaderObject::of(&loader) {
            return loader.load(resource, r#type);
        }
        let Value::Object(object) = &loader else {
            return Err(ConfigError::new(
                ConfigClass::Error,
                format!(
                    "Call to a member function load() on {}",
                    loader.debug_type()
                ),
            ));
        };
        let r#type = r#type.map_or(Value::Null, |t| Value::string(t.to_vec()));
        object
            .call_method("load", &[resource.clone(), r#type])
            .unwrap_or_else(|| {
                Err(php2rs_compatibility_tools::value::value::Thrown::new(
                    "Error",
                    format!("Call to undefined method {}::load()", object.class()),
                    0,
                ))
            })
            .map_err(|e| {
                ConfigError::new(
                    ConfigClass::Other {
                        class: e.class.clone(),
                        exception: true,
                    },
                    e.message.as_bytes().to_vec(),
                )
            })
    }

    fn supports(&self, _resource: &Value, _type: Option<&[u8]>) -> bool {
        true
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.resolver
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| ConfigError::new(ConfigClass::Error, "No resolver"))
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        *self.resolver.lock().unwrap_or_else(PoisonError::into_inner) = Some(resolver);
    }
}

/// `Router`.
pub struct Router {
    base: crate::router::Router,
    container: RouterContainer,
}

impl std::fmt::Debug for Router {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Router")
            .field("base", &self.base)
            .field("container", &self.container)
            .finish()
    }
}

/// `$this->resolve($value)` on each part of a route.
#[derive(Clone, Copy)]
struct Resolve<'a>(&'a Resolver);

impl Resolve<'_> {
    /// `resolve($value)`.
    fn value(self, value: &Value) -> Result<Value, RouterError> {
        match value {
            Value::Array(array) => {
                let mut resolved = array.clone();
                for (key, val) in array.iter() {
                    resolved.insert(key.clone(), self.value(val)?);
                }
                Ok(Value::Array(resolved))
            }
            Value::String(s) => Ok(Value::String(self.string(s.as_bytes())?.into())),
            other => Ok(other.clone()),
        }
    }

    /// `resolve($string)`: each `%name%` replaced, `%%` kept, then `%%`
    /// turned into `%`.
    fn string(self, value: &[u8]) -> Result<Vec<u8>, RouterError> {
        let mut escaped = Vec::with_capacity(value.len());
        let mut i = 0;
        while i < value.len() {
            if value[i] == b'%' {
                if value.get(i + 1) == Some(&b'%') {
                    escaped.extend_from_slice(b"%%");
                    i += 2;
                    continue;
                }
                // `%([^%\s]++)%`.
                let end = value[i + 1..]
                    .iter()
                    .position(|&b| b == b'%' || is_space(b))
                    .map(|p| i + 1 + p);
                if let Some(end) = end
                    && end > i + 1
                    && value[end] == b'%'
                {
                    escaped.extend(self.placeholder(&value[i + 1..end], value)?);
                    i = end + 1;
                    continue;
                }
            }
            escaped.push(value[i]);
            i += 1;
        }
        Ok(replace_escaped(&escaped))
    }

    /// The callback for one `%name%` match.
    fn placeholder(self, name: &[u8], value: &[u8]) -> Result<Vec<u8>, RouterError> {
        let shown = String::from_utf8_lossy(name);
        if is_env(name) {
            return Err(php_exception(
                &ErrorKind::Runtime.class(),
                format!("Using \"%{shown}%\" is not allowed in routing configuration."),
            ));
        }

        let resolved = self.0.param_fetcher.fetch(name)?;

        if let Value::String(s) = &resolved
            && contains_env_placeholder(s.as_bytes())
        {
            return Err(php_exception(
                &ErrorKind::Runtime.class(),
                format!(
                    "The container parameter \"{shown}\" resolves to an env var, which is not allowed in routing configuration."
                ),
            ));
        }

        if is_scalar(&resolved) {
            self.0
                .collected_parameters
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(PhpString::from(name.to_vec()), resolved.clone());

            let resolved = match &resolved {
                Value::String(s) => self.value(&Value::String(s.clone()))?,
                other => other.clone(),
            };

            if is_scalar(&resolved) {
                return Ok(match resolved {
                    Value::Bool(false) => b"0".to_vec(),
                    other => other
                        .to_php_string()
                        .map_or_default(|s| s.as_bytes().to_vec()),
                });
            }
        }

        Err(php_exception(
            &ErrorKind::Runtime.class(),
            format!(
                "The container parameter \"{shown}\", used in the route configuration value \"{}\", must be a string or numeric, but it is of type \"{}\".",
                String::from_utf8_lossy(value),
                resolved.debug_type()
            ),
        ))
    }

    /// `resolveParameters($collection)`.
    fn collection(self, collection: &RouteCollectionObject) -> Result<(), RouterError> {
        let mut routes = collection.lock();
        let names: Vec<PhpString> = routes.all().into_iter().map(|(n, _)| n.clone()).collect();
        for name in names {
            let Ok(Some(route)) = routes.get_mut(name.as_bytes()) else {
                continue;
            };
            for (key, value) in route.defaults().clone().iter() {
                let resolved = self.value(value)?;
                route.set_default(key_bytes(key).as_slice(), resolved)?;
            }
            for (key, value) in route.requirements().clone().iter() {
                let resolved = self.value(value)?;
                let regex = resolved.to_php_string().unwrap_or_default();
                route.set_requirement(key_bytes(key).as_slice(), regex.as_bytes())?;
            }
            let path = self.string(route.path().as_bytes())?;
            route.set_path(path)?;
            let host = self.string(route.host().as_bytes())?;
            route.set_host(host)?;

            let mut schemes = Vec::new();
            for scheme in route.schemes().clone().values() {
                let scheme = scheme.to_php_string().unwrap_or_default();
                schemes.extend(explode(&self.string(scheme.as_bytes())?));
            }
            route.set_schemes(schemes);

            let mut methods = Vec::new();
            for method in route.methods().clone().values() {
                let method = method.to_php_string().unwrap_or_default();
                methods.extend(explode(&self.string(method.as_bytes())?));
            }
            route.set_methods(methods);
            let condition = self.string(route.condition().as_bytes())?;
            route.set_condition(condition);
        }
        Ok(())
    }
}

/// Refuses a route that has a template but no controller.
fn check_templates(collection: &RouteCollectionObject) -> Result<(), RouterError> {
    for (name, route) in collection.lock().all() {
        let template = route.default_value(b"_template");
        if template.is_some_and(|template| !template.is_null())
            && !route.has_default(b"_controller")
        {
            return Err(RoutingError::new(
                Class::Logic,
                format!(
                    "The \"{}\" route has a template but no controller to render it.",
                    name.to_string_lossy()
                ),
            )
            .into());
        }
    }
    Ok(())
}

fn key_bytes(key: &php2rs_compatibility_tools::value::Key) -> Vec<u8> {
    match key {
        php2rs_compatibility_tools::value::Key::Int(i) => i.to_string().into_bytes(),
        php2rs_compatibility_tools::value::Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// `explode('|', $value)`.
fn explode(value: &[u8]) -> Vec<PhpString> {
    value
        .split(|&b| b == b'|')
        .map(|part| PhpString::from(part.to_vec()))
        .collect()
}

/// PCRE's `\s`.
const fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// `\w`.
const fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// `preg_match('/^env\((?:\w++:)*+\w++\)$/', $name)`.
fn is_env(name: &[u8]) -> bool {
    let Some(inner) = name
        .strip_prefix(b"env(")
        .and_then(|rest| rest.strip_suffix(b")"))
    else {
        return false;
    };
    inner
        .split(|&b| b == b':')
        .all(|part| !part.is_empty() && part.iter().copied().all(is_word))
}

/// `preg_match('/env_[a-f0-9]{16}_\w+_[a-f0-9]{32}/Ui', $value)`.
fn contains_env_placeholder(value: &[u8]) -> bool {
    let hex = |s: &[u8]| s.iter().all(u8::is_ascii_hexdigit);
    (0..value.len()).any(|start| {
        let Some(rest) = value.get(start..) else {
            return false;
        };
        if rest.len() < 4 || !rest[..4].eq_ignore_ascii_case(b"env_") {
            return false;
        }
        let Some(after) = rest
            .get(4..20)
            .filter(|h| hex(h))
            .and_then(|_| rest.get(20..))
        else {
            return false;
        };
        if after.first() != Some(&b'_') {
            return false;
        }
        let word = &after[1..];
        (1..word.len())
            .take_while(|&j| is_word(word[j - 1]))
            .any(|j| word[j] == b'_' && word.get(j + 1..j + 33).is_some_and(hex))
    })
}

fn is_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
    )
}

/// `str_replace('%%', '%', $value)`.
fn replace_escaped(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    let mut i = 0;
    while i < value.len() {
        if value[i] == b'%' && value.get(i + 1) == Some(&b'%') {
            out.push(b'%');
            i += 2;
        } else {
            out.push(value[i]);
            i += 1;
        }
    }
    out
}

impl Router {
    /// `new Router($container, $resource, $options, $context,
    /// $parameters, $logger, $defaultLocale)`.
    pub fn new(
        container: RouterContainer,
        resource: Value,
        options: &PhpArray,
        context: Option<RequestContext>,
        parameters: Option<Arc<dyn psr_container::ContainerInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        default_locale: Option<PhpString>,
    ) -> Result<Self, RouterError> {
        let loader: Arc<dyn LoaderInterface> = Arc::new(RoutingLoader {
            container: container.clone(),
            resolver: Mutex::new(None),
        });
        let mut base = crate::router::Router::new(
            loader,
            resource,
            &PhpArray::new(),
            Some(context.unwrap_or_default()),
            logger,
            default_locale,
        )?;
        base.register_matcher_class(
            REDIRECTABLE_COMPILED_URL_MATCHER,
            true,
            Arc::new(|routes, context| {
                let routes = match routes {
                    crate::router::MatcherRoutes::Compiled(routes) => routes,
                    crate::router::MatcherRoutes::Collection(_) => {
                        crate::compiled_url_matcher::CompiledRoutes::default()
                    }
                };
                Ok(
                    Box::new(RedirectableCompiledUrlMatcher::new(routes, context))
                        as Box<dyn RouterMatcher>,
                )
            }),
        );
        base.set_options(options)?;

        let param_fetcher = match (parameters, &container) {
            (Some(parameters), _) => ParamFetcher::Get(parameters),
            (None, RouterContainer::Symfony(container)) => {
                ParamFetcher::GetParameter(container.clone())
            }
            (None, RouterContainer::Psr(_)) => {
                return Err(php_exception(
                    "LogicException",
                    format!(
                        "You should either pass a \"{SYMFONY_CONTAINER_INTERFACE}\" instance or provide the $parameters argument of the \"{CLASS}::__construct\" method."
                    ),
                ));
            }
        };

        let resolver = Arc::new(Resolver {
            param_fetcher,
            collected_parameters: Mutex::new(PhpArray::new()),
        });
        let collection_loaded: CollectionLoaded = Arc::new(move |collection| {
            check_templates(collection)?;
            Resolve(&resolver).collection(collection)?;
            let parameters = resolver
                .collected_parameters
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            collection
                .lock()
                .add_resource(Arc::new(ContainerParametersResource::new(parameters)));

            let fetch = |name: &[u8]| {
                resolver.param_fetcher.fetch(name).map(|value| {
                    value
                        .to_php_string()
                        .map_or_default(|s| s.as_bytes().to_vec())
                })
            };
            let container_file = fetch(b"kernel.build_dir").and_then(|build_dir| {
                let class = fetch(b"kernel.container_class")?;
                Ok([build_dir.as_slice(), b"/", &class, b".php"].concat())
            });
            match container_file {
                Ok(file) => {
                    let resource: Arc<dyn symfony_config::resource::ResourceInterface> =
                        if php2rs_compatibility_tools::value::path::to_path(&file)
                            .is_some_and(|file| file.exists())
                        {
                            Arc::new(FileResource::new(&file)?)
                        } else {
                            Arc::new(FileExistenceResource::new(&file))
                        };
                    collection.lock().add_resource(resource);
                }
                Err(e) if is_parameter_not_found(&e) => {}
                Err(e) => return Err(e),
            }
            Ok(())
        });
        base.set_collection_loaded(collection_loaded);

        Ok(Self { base, container })
    }

    /// The parent `Router`.
    pub const fn base(&self) -> &crate::router::Router {
        &self.base
    }

    /// The parent `Router`, for the calls this class does not override.
    pub const fn base_mut(&mut self) -> &mut crate::router::Router {
        &mut self.base
    }

    /// `getRouteCollection()`.
    pub fn get_route_collection(&mut self) -> Result<Arc<RouteCollectionObject>, RouterError> {
        self.base.get_route_collection()
    }

    /// `getMatcher()`.
    pub fn get_matcher(&mut self) -> Result<&mut dyn RouterMatcher, RouterError> {
        self.base.get_matcher()
    }

    /// `generate($name, $parameters, $referenceType)`.
    pub fn generate(
        &mut self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RouterError> {
        self.base.generate(name, parameters, reference_type)
    }

    /// `match($pathinfo)`.
    pub fn match_path(&mut self, pathinfo: &[u8]) -> Result<PhpArray, RouterError> {
        self.base.match_path(pathinfo)
    }

    /// `matchRequest($request)`.
    pub fn match_request(
        &mut self,
        request: &mut symfony_http_foundation::request::Request,
    ) -> Result<PhpArray, RouterError> {
        self.base.match_request(request)
    }

    /// `warmUp($cacheDir, $buildDir)`: builds the matcher and the
    /// generator with `cache_dir` set to the build directory, and returns
    /// their classes.
    pub fn warm_up(
        &mut self,
        cache_dir: &str,
        build_dir: Option<&str>,
    ) -> Result<PhpArray, RouterError> {
        let current_dir = self.base.get_option(b"cache_dir")?.clone();
        if current_dir.is_null() {
            return Ok(PhpArray::new());
        }

        self.base
            .set_option(b"cache_dir", Value::from(build_dir.unwrap_or(cache_dir)))?;
        self.base.get_matcher()?;
        self.base.get_generator()?;

        self.base.set_option(b"cache_dir", current_dir)?;

        Ok(php_array![
            self.base.get_option(b"generator_class")?.clone(),
            self.base.get_option(b"matcher_class")?.clone(),
        ])
    }

    /// `getSubscribedServices()`.
    pub fn get_subscribed_services() -> PhpArray {
        php_array!["routing.loader" => symfony_config::loader::loader_object::LOADER_INTERFACE]
    }

    /// The container the router was given.
    pub const fn container(&self) -> &RouterContainer {
        &self.container
    }
}
