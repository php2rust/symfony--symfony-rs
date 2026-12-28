//! Port of Symfony\Component\Routing\Router.php, with RouterInterface.php:
//! the routes a config loader gives for a resource, with the matcher and
//! the generator built from them on first use (feature `config`).
//!
//! The `matcher_class` and `generator_class` options name a class, as
//! upstream's do: [`Router::register_matcher_class`] and
//! [`Router::register_generator_class`] say how a class is built and
//! whether it is a compiled one (`is_a(..., CompiledUrlMatcher::class)`),
//! which receives the compiled routes instead of the collection. The
//! routing classes are registered: `UrlMatcher`, `CompiledUrlMatcher`,
//! `UrlGenerator` and `CompiledUrlGenerator`. Another class name throws
//! PHP's `Class "%s" not found`.
//!
//! With a `cache_dir`, upstream writes the compiled routes as PHP files
//! (`url_matching_routes.php`, `url_generating_routes.php`) through the
//! config cache and `require`s them. Writing PHP code is not ported (owner,
//! November 24): the compiled routes are built in memory as without a
//! cache directory, and `setConfigCacheFactory()` only keeps the factory.
//! The `matcher_dumper_class` and `generator_dumper_class` options are
//! kept for `getOption()` and not used. Expression language providers
//! ([`ExpressionLanguageProviderObject`] values) go, as upstream's, to the
//! matcher dumper with a `cache_dir`, else to the matcher (a matcher class
//! whose [`RouterMatcher::add_expression_language_provider`] says it has
//! no such method does not get them).
//!
//! [`ExpressionLanguageProviderObject`]: crate::url_matcher::ExpressionLanguageProviderObject
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Router.php RouterInterface.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_log::LoggerInterface;
use symfony_config::loader::LoaderInterface;
use symfony_http_foundation::request::Request;

use crate::compiled_url_generator::CompiledUrlGenerator;
use crate::compiled_url_generator_dumper::CompiledUrlGeneratorDumper;
use crate::compiled_url_matcher::{CompiledRoutes, CompiledUrlMatcher};
use crate::compiled_url_matcher_dumper::CompiledUrlMatcherDumper;
use crate::exception::{Class, Error};
use crate::redirectable_url_matcher::RedirectableUrlMatcherInterface;
use crate::request_context::{RequestContext, RunWith};
use crate::route_collection::{ROUTE_COLLECTION_CLASS, RouteCollection, RouteCollectionObject};
use crate::url_generator::{
    ConfigurableRequirementsInterface, ReferenceType, UrlGenerator, UrlGeneratorInterface,
};
use crate::url_matcher::{
    ExpressionLanguageProvider, ExpressionLanguageProviderObject, UrlMatcher,
};

/// `Router::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Router";
/// `UrlMatcher::class`.
pub const URL_MATCHER: &str = "Symfony\\Component\\Routing\\Matcher\\UrlMatcher";
/// `CompiledUrlMatcher::class`.
pub const COMPILED_URL_MATCHER: &str = "Symfony\\Component\\Routing\\Matcher\\CompiledUrlMatcher";
/// `UrlGenerator::class`.
pub const URL_GENERATOR: &str = "Symfony\\Component\\Routing\\Generator\\UrlGenerator";
/// `CompiledUrlGenerator::class`.
pub const COMPILED_URL_GENERATOR: &str =
    "Symfony\\Component\\Routing\\Generator\\CompiledUrlGenerator";
const GENERATOR_DUMPER: &str =
    "Symfony\\Component\\Routing\\Generator\\Dumper\\CompiledUrlGeneratorDumper";
const MATCHER_DUMPER: &str =
    "Symfony\\Component\\Routing\\Matcher\\Dumper\\CompiledUrlMatcherDumper";

/// What a router call throws: a routing exception, or the loader's.
#[derive(Debug, Clone)]
pub enum RouterError {
    Routing(Error),
    Config(symfony_config::Error),
}

impl From<Error> for RouterError {
    fn from(e: Error) -> Self {
        Self::Routing(e)
    }
}

impl From<symfony_config::Error> for RouterError {
    fn from(e: symfony_config::Error) -> Self {
        Self::Config(e)
    }
}

impl RouterError {
    /// The exception's class.
    pub fn class(&self) -> &str {
        match self {
            Self::Routing(e) => e.class().name(),
            Self::Config(e) => e.class().name(),
        }
    }

    /// The exception's message.
    pub fn message(&self) -> &[u8] {
        match self {
            Self::Routing(e) => e.message().as_bytes(),
            Self::Config(e) => e.get_message(),
        }
    }
}

impl fmt::Display for RouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {}",
            self.class(),
            String::from_utf8_lossy(self.message())
        )
    }
}

impl std::error::Error for RouterError {}

/// What `getMatcher()` returns: `UrlMatcherInterface|RequestMatcherInterface`.
pub trait RouterMatcher: Any + Send + Sync {
    /// The matcher's class.
    fn class(&self) -> &str;

    /// `match($pathinfo)`; `None` for a matcher that is only a
    /// `RequestMatcherInterface`.
    fn match_path(&self, pathinfo: &[u8]) -> Option<Result<PhpArray, Error>>;

    /// `matchRequest($request)`; `None` for a matcher that is not a
    /// `RequestMatcherInterface`.
    fn match_request(&self, request: &mut Request) -> Option<Result<PhpArray, Error>>;

    /// `setContext($context)`.
    fn set_context(&mut self, context: RequestContext);

    /// `addExpressionLanguageProvider($provider)`, when the matcher has
    /// the method (`method_exists()`): false when it has not.
    fn add_expression_language_provider(&mut self, _provider: ExpressionLanguageProvider) -> bool {
        false
    }
}

impl RouterMatcher for UrlMatcher {
    fn class(&self) -> &str {
        URL_MATCHER
    }

    fn match_path(&self, pathinfo: &[u8]) -> Option<Result<PhpArray, Error>> {
        Some(Self::match_path(self, pathinfo))
    }

    fn match_request(&self, request: &mut Request) -> Option<Result<PhpArray, Error>> {
        Some(Self::match_request(self, request))
    }

    fn set_context(&mut self, context: RequestContext) {
        Self::set_context(self, context);
    }

    fn add_expression_language_provider(&mut self, provider: ExpressionLanguageProvider) -> bool {
        Self::add_expression_language_provider(self, provider);
        true
    }
}

impl<R: RedirectableUrlMatcherInterface + Send + Sync + 'static> RouterMatcher
    for CompiledUrlMatcher<R>
{
    fn class(&self) -> &str {
        COMPILED_URL_MATCHER
    }

    fn match_path(&self, pathinfo: &[u8]) -> Option<Result<PhpArray, Error>> {
        Some(Self::match_path(self, pathinfo))
    }

    fn match_request(&self, request: &mut Request) -> Option<Result<PhpArray, Error>> {
        Some(Self::match_request(self, request))
    }

    fn set_context(&mut self, context: RequestContext) {
        Self::set_context(self, context);
    }

    /// Inherited from `UrlMatcher`: the conditions are the compiled
    /// routes' `$checkCondition`, so the provider is not used.
    fn add_expression_language_provider(&mut self, _provider: ExpressionLanguageProvider) -> bool {
        true
    }
}

/// What `getGenerator()` returns: a `UrlGeneratorInterface`.
pub trait RouterGenerator: UrlGeneratorInterface + Any + Send + Sync {
    /// The generator's class.
    fn class(&self) -> &str;

    /// `$generator instanceof ConfigurableRequirementsInterface`.
    fn as_configurable(&mut self) -> Option<&mut dyn ConfigurableRequirementsInterface>;

    /// `$this->defaultLocale`, for a generator that has one.
    fn default_locale(&self) -> Option<&PhpString>;
}

impl RouterGenerator for UrlGenerator {
    fn class(&self) -> &str {
        URL_GENERATOR
    }

    fn as_configurable(&mut self) -> Option<&mut dyn ConfigurableRequirementsInterface> {
        Some(self)
    }

    fn default_locale(&self) -> Option<&PhpString> {
        Self::default_locale(self)
    }
}

impl RouterGenerator for CompiledUrlGenerator {
    fn class(&self) -> &str {
        COMPILED_URL_GENERATOR
    }

    fn as_configurable(&mut self) -> Option<&mut dyn ConfigurableRequirementsInterface> {
        Some(self)
    }

    fn default_locale(&self) -> Option<&PhpString> {
        Self::default_locale(self)
    }
}

/// The routes a matcher class is built from.
#[derive(Debug, Clone)]
pub enum MatcherRoutes {
    /// The collection, for a class that is not a `CompiledUrlMatcher`.
    Collection(Box<RouteCollection>),
    /// `(new CompiledUrlMatcherDumper($routes))->getCompiledRoutes()`.
    Compiled(CompiledRoutes),
}

/// The routes a generator class is built from.
#[derive(Debug, Clone)]
pub enum GeneratorRoutes {
    /// The collection, for a class that is not a `CompiledUrlGenerator`.
    Collection(Box<RouteCollection>),
    /// `array_merge($dumper->getCompiledRoutes(), $dumper->getCompiledAliases())`.
    Compiled(crate::compiled_url_generator::CompiledRoutes),
}

/// `new $class($routes, $context)`.
pub type MatcherFactory = Arc<
    dyn Fn(MatcherRoutes, RequestContext) -> Result<Box<dyn RouterMatcher>, Error> + Send + Sync,
>;

/// `new $class($routes, $context, $logger, $defaultLocale)`.
pub type GeneratorFactory = Arc<
    dyn Fn(
            GeneratorRoutes,
            RequestContext,
            Option<Arc<dyn LoggerInterface>>,
            Option<PhpString>,
        ) -> Result<Box<dyn RouterGenerator>, Error>
        + Send
        + Sync,
>;

/// A class the options may name: whether it is a compiled one, and how
/// it is built.
#[derive(Clone)]
struct Registered<F> {
    class: String,
    compiled: bool,
    factory: F,
}

/// `Router`.
pub struct Router {
    loader: Arc<dyn LoaderInterface>,
    resource: Value,
    options: PhpArray,
    context: RequestContext,
    logger: Option<Arc<dyn LoggerInterface>>,
    default_locale: Option<PhpString>,
    collection: Option<Arc<RouteCollectionObject>>,
    matcher: Option<Box<dyn RouterMatcher>>,
    generator: Option<Box<dyn RouterGenerator>>,
    config_cache_factory: Option<Value>,
    expression_language_providers: Vec<Value>,
    matcher_classes: Vec<Registered<MatcherFactory>>,
    generator_classes: Vec<Registered<GeneratorFactory>>,
    collection_loaded: Option<CollectionLoaded>,
}

/// What a subclass's `getRouteCollection()` override does with the
/// collection the parent loaded, before it is kept (`FrameworkBundle`'s
/// router resolves container parameters in it).
pub type CollectionLoaded =
    Arc<dyn Fn(&Arc<RouteCollectionObject>) -> Result<(), RouterError> + Send + Sync>;

impl fmt::Debug for Router {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Router")
            .field("resource", &self.resource)
            .field("options", &self.options)
            .field("context", &self.context)
            .finish_non_exhaustive()
    }
}

impl Router {
    /// `new Router($loader, $resource, $options, $context, $logger,
    /// $defaultLocale)`.
    pub fn new(
        loader: Arc<dyn LoaderInterface>,
        resource: Value,
        options: &PhpArray,
        context: Option<RequestContext>,
        logger: Option<Arc<dyn LoggerInterface>>,
        default_locale: Option<PhpString>,
    ) -> Result<Self, Error> {
        let mut this = Self {
            loader,
            resource,
            options: PhpArray::new(),
            context: context.unwrap_or_default(),
            logger,
            default_locale,
            collection: None,
            matcher: None,
            generator: None,
            config_cache_factory: None,
            expression_language_providers: Vec::new(),
            matcher_classes: Vec::new(),
            generator_classes: Vec::new(),
            collection_loaded: None,
        };
        this.register_matcher_class(
            URL_MATCHER,
            false,
            Arc::new(|routes, context| {
                let routes = match routes {
                    MatcherRoutes::Collection(routes) => *routes,
                    MatcherRoutes::Compiled(_) => RouteCollection::new(),
                };
                Ok(Box::new(UrlMatcher::new(routes, context)))
            }),
        );
        this.register_matcher_class(
            COMPILED_URL_MATCHER,
            true,
            Arc::new(|routes, context| {
                let routes = match routes {
                    MatcherRoutes::Compiled(routes) => routes,
                    MatcherRoutes::Collection(_) => CompiledRoutes::default(),
                };
                Ok(Box::new(CompiledUrlMatcher::new(routes, context)))
            }),
        );
        this.register_generator_class(
            URL_GENERATOR,
            false,
            Arc::new(|routes, context, logger, default_locale| {
                let routes = match routes {
                    GeneratorRoutes::Collection(routes) => *routes,
                    GeneratorRoutes::Compiled(_) => RouteCollection::new(),
                };
                Ok(Box::new(UrlGenerator::new(
                    routes,
                    context,
                    logger,
                    default_locale,
                )))
            }),
        );
        this.register_generator_class(
            COMPILED_URL_GENERATOR,
            true,
            Arc::new(|routes, context, logger, default_locale| {
                let routes = match routes {
                    GeneratorRoutes::Compiled(routes) => routes,
                    GeneratorRoutes::Collection(_) => {
                        crate::compiled_url_generator::CompiledRoutes::new()
                    }
                };
                Ok(Box::new(CompiledUrlGenerator::new(
                    routes,
                    context,
                    logger,
                    default_locale,
                )))
            }),
        );
        this.set_options(options)?;
        Ok(this)
    }

    /// Says how to build the matcher class `class`, and whether it is a
    /// `CompiledUrlMatcher` (it then receives the compiled routes).
    pub fn register_matcher_class(&mut self, class: &str, compiled: bool, factory: MatcherFactory) {
        self.matcher_classes
            .retain(|r| !r.class.eq_ignore_ascii_case(class));
        self.matcher_classes.push(Registered {
            class: class.to_owned(),
            compiled,
            factory,
        });
    }

    /// Says how to build the generator class `class`, and whether it is a
    /// `CompiledUrlGenerator`.
    pub fn register_generator_class(
        &mut self,
        class: &str,
        compiled: bool,
        factory: GeneratorFactory,
    ) {
        self.generator_classes
            .retain(|r| !r.class.eq_ignore_ascii_case(class));
        self.generator_classes.push(Registered {
            class: class.to_owned(),
            compiled,
            factory,
        });
    }

    /// `setOptions($options)`: the defaults, with the options given.
    pub fn set_options(&mut self, options: &PhpArray) -> Result<(), Error> {
        let mut defaults = PhpArray::new();
        for (key, value) in [
            ("cache_dir", Value::Null),
            ("debug", Value::Bool(false)),
            ("generator_class", Value::string(COMPILED_URL_GENERATOR)),
            ("generator_dumper_class", Value::string(GENERATOR_DUMPER)),
            ("matcher_class", Value::string(COMPILED_URL_MATCHER)),
            ("matcher_dumper_class", Value::string(MATCHER_DUMPER)),
            ("resource_type", Value::Null),
            ("strict_requirements", Value::Bool(true)),
        ] {
            defaults.insert(Key::from_bytes(key.as_bytes()), value);
        }
        self.options = defaults;

        // check option names and live merge, if errors are encountered Exception will be thrown
        let mut invalid: Vec<Vec<u8>> = Vec::new();
        for (key, value) in options.iter() {
            if self.options.get(key).is_some() {
                self.options.insert(key.clone(), value.clone());
            } else {
                invalid.push(key.bytes().into_owned());
            }
        }

        if !invalid.is_empty() {
            let mut message = b"The Router does not support the following options: \"".to_vec();
            message.extend(invalid.join(b"\", \"".as_slice()));
            message.extend_from_slice(b"\".");
            return Err(Error::new(Class::PhpInvalidArgument, message));
        }
        Ok(())
    }

    /// `setOption($key, $value)`.
    pub fn set_option(&mut self, key: &[u8], value: Value) -> Result<(), Error> {
        let key = Key::from_bytes(key);
        if self.options.get(&key).is_none() {
            return Err(unsupported_option(&key));
        }
        self.options.insert(key, value);
        Ok(())
    }

    /// `getOption($key)`.
    pub fn get_option(&self, key: &[u8]) -> Result<&Value, Error> {
        let key = Key::from_bytes(key);
        self.options
            .get(&key)
            .ok_or_else(|| unsupported_option(&key))
    }

    /// An option, known to be set.
    fn option(&self, key: &str) -> &Value {
        self.options
            .get(&Key::from_bytes(key.as_bytes()))
            .unwrap_or(&Value::Null)
    }

    /// `getRouteCollection()`: what the loader returns for the resource,
    /// loaded once.
    pub fn get_route_collection(&mut self) -> Result<Arc<RouteCollectionObject>, RouterError> {
        if let Some(collection) = &self.collection {
            return Ok(collection.clone());
        }
        let resource_type = match self.option("resource_type") {
            Value::Null => None,
            other => Some(other.to_php_string_or_stringable().unwrap_or_default()),
        };
        let loaded = self.loader.load(
            &self.resource,
            resource_type.as_ref().map(PhpString::as_bytes),
        )?;
        let collection = RouteCollectionObject::of(&loaded).ok_or_else(|| {
            Error::new(
                Class::PhpTypeError,
                format!(
                    "{CLASS}::getRouteCollection(): Return value must be of type {ROUTE_COLLECTION_CLASS}, {} returned",
                    loaded.debug_type()
                ),
            )
        })?;
        if let Some(collection_loaded) = &self.collection_loaded {
            collection_loaded(&collection)?;
        }
        self.collection = Some(collection.clone());
        Ok(collection)
    }

    /// Sets what is done with the loaded collection before
    /// `getRouteCollection()` keeps it: a subclass's override of
    /// `getRouteCollection()`, which every caller (`getMatcher()`,
    /// `getGenerator()`) goes through.
    pub fn set_collection_loaded(&mut self, collection_loaded: CollectionLoaded) {
        self.collection_loaded = Some(collection_loaded);
    }

    /// `setContext($context)`.
    pub fn set_context(&mut self, context: RequestContext) {
        self.context = context.clone();

        if let Some(matcher) = &mut self.matcher {
            matcher.set_context(context.clone());
        }
        if let Some(generator) = &mut self.generator {
            generator.set_context(context);
        }
    }

    /// `$context->runWith($callback, ...)` for the context of this router:
    /// its matcher and its generator use the values while the callback
    /// runs, and get the context back afterwards.
    pub fn run_with<T>(
        &mut self,
        callback: impl FnOnce(&mut Self) -> T,
        values: &RunWith<'_>,
    ) -> T {
        let original = self.context.clone();
        let changed = self.context.run_with(|context| context.clone(), values);
        self.set_context(changed);
        let result = callback(self);
        self.set_context(original);
        result
    }

    /// `getContext()`.
    pub fn context(&self) -> &RequestContext {
        &self.context
    }

    /// `setConfigCacheFactory($configCacheFactory)`: kept, not used (see
    /// the module documentation).
    pub fn set_config_cache_factory(&mut self, config_cache_factory: Value) {
        self.config_cache_factory = Some(config_cache_factory);
    }

    /// `addExpressionLanguageProvider($provider)`: an
    /// [`ExpressionLanguageProviderObject`] value.
    ///
    /// [`ExpressionLanguageProviderObject`]: crate::url_matcher::ExpressionLanguageProviderObject
    pub fn add_expression_language_provider(&mut self, provider: Value) {
        self.expression_language_providers.push(provider);
    }

    /// `generate($name, $parameters, $referenceType)`.
    pub fn generate(
        &mut self,
        name: &[u8],
        parameters: PhpArray,
        reference_type: ReferenceType,
    ) -> Result<PhpString, RouterError> {
        Ok(self
            .get_generator()?
            .generate(name, parameters, reference_type)?)
    }

    /// `match($pathinfo)`.
    pub fn match_path(&mut self, pathinfo: &[u8]) -> Result<PhpArray, RouterError> {
        let matcher = self.get_matcher()?;
        match matcher.match_path(pathinfo) {
            Some(result) => Ok(result?),
            None => Err(undefined_method(matcher.class(), "match").into()),
        }
    }

    /// `matchRequest($request)`: through the matcher's `matchRequest()`,
    /// or `match()` of the request's path info for a matcher that only
    /// implements `UrlMatcherInterface`.
    pub fn match_request(&mut self, request: &mut Request) -> Result<PhpArray, RouterError> {
        let matcher = self.get_matcher()?;
        if let Some(result) = matcher.match_request(request) {
            return Ok(result?);
        }
        // fallback to the default UrlMatcherInterface
        let pathinfo = request.get_path_info().map_err(Error::from)?;
        match matcher.match_path(pathinfo.as_bytes()) {
            Some(result) => Ok(result?),
            None => Err(undefined_method(matcher.class(), "match").into()),
        }
    }

    /// Sets the matcher, as a subclass or a test does through the
    /// protected `$matcher`.
    pub fn set_matcher(&mut self, matcher: Box<dyn RouterMatcher>) {
        self.matcher = Some(matcher);
    }

    /// `getMatcher()`.
    pub fn get_matcher(&mut self) -> Result<&mut dyn RouterMatcher, RouterError> {
        if self.matcher.is_none() {
            let class = class_name(self.option("matcher_class"));
            let registered = self
                .matcher_classes
                .iter()
                .find(|r| r.class.eq_ignore_ascii_case(&class))
                .cloned()
                .ok_or_else(|| class_not_found(&class))?;
            let collection = self.get_route_collection()?;
            let routes = collection.lock().clone();
            let cached = self.option("cache_dir").is_truthy();
            let providers = self
                .expression_language_providers
                .iter()
                .map(|provider| {
                    ExpressionLanguageProviderObject::of(provider).ok_or_else(|| {
                        Error::new(
                            Class::NotPorted,
                            "an expression language provider that is not an ExpressionLanguageProviderObject",
                        )
                    })
                })
                .collect::<Result<Vec<_>, Error>>()?;
            let routes = if registered.compiled {
                let mut dumper = CompiledUrlMatcherDumper::new(routes);
                if cached {
                    for provider in &providers {
                        dumper.add_expression_language_provider(Arc::clone(provider));
                    }
                }
                MatcherRoutes::Compiled(dumper.get_compiled_routes()?)
            } else {
                MatcherRoutes::Collection(Box::new(routes))
            };
            let mut matcher = (registered.factory)(routes, self.context.clone())?;
            if !cached {
                for provider in providers {
                    if !matcher.add_expression_language_provider(provider) {
                        break;
                    }
                }
            }
            self.matcher = Some(matcher);
        }
        match &mut self.matcher {
            Some(matcher) => Ok(matcher.as_mut()),
            None => Err(Error::new(Class::NotPorted, "no matcher").into()),
        }
    }

    /// Sets the generator, as a subclass does through the protected
    /// `$generator`.
    pub fn set_generator(&mut self, generator: Box<dyn RouterGenerator>) {
        self.generator = Some(generator);
    }

    /// `getGenerator()`.
    pub fn get_generator(&mut self) -> Result<&mut dyn RouterGenerator, RouterError> {
        if self.generator.is_none() {
            let class = class_name(self.option("generator_class"));
            let registered = self
                .generator_classes
                .iter()
                .find(|r| r.class.eq_ignore_ascii_case(&class))
                .cloned()
                .ok_or_else(|| class_not_found(&class))?;
            let collection = self.get_route_collection()?;
            let routes = collection.lock().clone();
            let routes = if registered.compiled {
                let generator_dumper = CompiledUrlGeneratorDumper::new(routes);
                let mut compiled = generator_dumper.compiled_routes()?;
                for (name, route) in generator_dumper.compiled_aliases()?.iter() {
                    compiled.insert(name.clone(), route.clone());
                }
                GeneratorRoutes::Compiled(compiled)
            } else {
                GeneratorRoutes::Collection(Box::new(routes))
            };
            let mut generator = (registered.factory)(
                routes,
                self.context.clone(),
                self.logger.clone(),
                self.default_locale.clone(),
            )?;

            let strict = match self.option("strict_requirements") {
                Value::Null => None,
                other => Some(other.is_truthy()),
            };
            if let Some(configurable) = generator.as_configurable() {
                configurable.set_strict_requirements(strict);
            }
            self.generator = Some(generator);
        }
        match &mut self.generator {
            Some(generator) => Ok(generator.as_mut()),
            None => Err(Error::new(Class::NotPorted, "no generator").into()),
        }
    }

    /// The loader (upstream's protected `$loader`).
    pub fn loader(&self) -> &Arc<dyn LoaderInterface> {
        &self.loader
    }

    /// The resource (upstream's protected `$resource`).
    pub fn resource(&self) -> &Value {
        &self.resource
    }
}

/// A class option's name, without a leading backslash.
fn class_name(value: &Value) -> String {
    let name = value.to_php_string_or_stringable().unwrap_or_default();
    let name = String::from_utf8_lossy(name.as_bytes()).into_owned();
    name.trim_start_matches('\\').to_owned()
}

fn class_not_found(class: &str) -> Error {
    Error::new(Class::PhpError, format!("Class \"{class}\" not found"))
}

fn undefined_method(class: &str, method: &str) -> Error {
    Error::new(
        Class::PhpError,
        format!("Call to undefined method {class}::{method}()"),
    )
}

/// `The Router does not support the "%s" option.`
fn unsupported_option(key: &Key) -> Error {
    let mut message = b"The Router does not support the \"".to_vec();
    message.extend_from_slice(&key.bytes());
    message.extend_from_slice(b"\" option.");
    Error::new(Class::PhpInvalidArgument, message)
}
