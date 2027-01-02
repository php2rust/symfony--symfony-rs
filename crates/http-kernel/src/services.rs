//! The constructors of the `HttpKernel` services of `FrameworkBundle`
//! (`Resources/config/services.php`, `web.php`, `error_renderer.php`):
//! what a container needs so that a booted kernel handles a request. Not
//! upstream's: PHP's container runs `new $class(...$arguments)`; a Rust
//! container calls these.
//!
//! Each service is a PHP object that holds the Rust one:
//! [`ControllerResolverObject`], [`ArgumentResolverObject`],
//! [`ValueResolverObject`], [`ArgumentMetadataFactoryObject`],
//! [`ErrorControllerObject`], [`ErrorRendererObject`], an
//! [`HttpKernelObject`] for `http_kernel`, and a `CallableObject` for
//! each event subscriber.
//!
//! The controller resolvers and `BackedEnumValueResolver` know the
//! classes and enums of the thread's declared [`program`]. Its classes
//! always hold `ErrorController`, the `error_controller` service's class
//! (`__invoke()` and `preview()`).
//!
//! `DateTimeValueResolver` takes the `clock` service as a [`ValueClock`]
//! when the object has a `now` method.
//!
//! Not here: `RequestPayloadValueResolver`, whose constructor the
//! application gives (framework-bundle's `payload_services`), and output
//! buffering (`HtmlErrorRenderer::getAndCleanOutputBuffer()` gives a
//! closure that returns `''`, as PHP does when no buffer was started after
//! the request's).
//!
//! Upstream: none

use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, ops};
use psr_log::LoggerInterface;
use symfony_clock::php::DateTimeImmutable;
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::container_builder::ServiceContainer;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::service_object::initialize_lazy_object;
use symfony_error_handler::error_renderer::html_error_renderer::{
    Debug, DebugLogger, HtmlErrorRenderer, OutputBuffer,
};
use symfony_error_handler::{ErrorRendererInterface, FileLinkFormatter};
use symfony_event_dispatcher::EventSubscriber;
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, dispatcher_of, register_event_converter, register_event_reader,
};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response_object::ResponseObject;
use symfony_http_foundation::uri_signer::{DefaultExpiration, Expiration, Secrets, UriSigner};
use symfony_routing::request_context::RequestContext;
use symfony_routing::request_context_object::RequestContextObject;

use crate::argument_resolver::{
    ArgumentResolver, NamedResolvers, ResolverFactory, Resolvers, ValueResolverInterface,
};
use crate::backed_enum_value_resolver::BackedEnumValueResolver;
use crate::cache_attribute_listener::{self, CacheAttributeListener};
use crate::container_controller_resolver::{
    ContainerControllerResolver, ControllerContainer, DependencyInjectionContainer,
};
use crate::controller::{
    ArgumentResolverInterface, Controller, ControllerResolverInterface, ControllerResult,
    Parameter, REQUEST_CLASS, as_request,
};
use crate::controller_attributes_listener::ControllerAttributesListener;
use crate::controller_metadata::{
    ArgumentMetadata, ArgumentMetadataFactory, ArgumentMetadataFactoryInterface,
};
use crate::controller_resolver::{Class, ClassRegistry as Program, ControllerResolver, Method};
use crate::date_time_value_resolver::{DateTimeValueResolver, ResolverClock};
use crate::disallow_robots_indexing_listener::{self, DisallowRobotsIndexingListener};
use crate::error_controller::{self, ErrorController};
use crate::error_listener::{self, ErrorListener, ExceptionMapping};
use crate::exception::{PhpClass, PhpException, Throwable, class_of};
use crate::expression_services::ExpressionLanguageObject;
use crate::flatten_exception_object::{FlattenExceptionObject, PhpErrorRenderer};
use crate::http_kernel::{HttpKernel, Options};
use crate::is_signature_valid_attribute_listener::{self, IsSignatureValidAttributeListener};
use crate::kernel::HttpKernelObject;
use crate::locale_aware_listener::{self, LocaleAwareListener};
use crate::locale_listener::{self, LocaleListener};
use crate::lock_value_resolver::LockValueResolver;
use crate::query_parameter_value_resolver::QueryParameterValueResolver;
use crate::rate_limit_value_resolver::RateLimitValueResolver;
use crate::request_header_value_resolver::RequestHeaderValueResolver;
use crate::response_listener::{self, ResponseListener};
use crate::router_listener::RequestContextAwareInterface;
use crate::service_value_resolver::ServiceValueResolver;
use crate::session_listener::{self, SessionListener};
use crate::throwable_object::{ErrorView, throwable_of};
use crate::uid_value_resolver::UidValueResolver;
use crate::validate_request_listener::{self, ValidateRequestListener};
use crate::value_resolver::{
    DefaultValueResolver, RequestAttributeValueResolver, RequestValueResolver,
    SessionValueResolver, VariadicValueResolver,
};
use crate::{attribute, controller_attributes_listener, event_object, program};

pub mod error_handler_configurator;
mod fragments;

pub use fragments::{
    ESI_FRAGMENT_RENDERER, HINCLUDE_FRAGMENT_RENDERER, SSI_FRAGMENT_RENDERER, surrogate_argument,
};

/// `Symfony\Component\HttpKernel\HttpKernel`.
pub const HTTP_KERNEL: &str = "Symfony\\Component\\HttpKernel\\HttpKernel";
/// `Symfony\Component\HttpKernel\Controller\ContainerControllerResolver`.
pub const CONTAINER_CONTROLLER_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ContainerControllerResolver";
/// `Symfony\Component\HttpKernel\Controller\ArgumentResolver`.
pub const ARGUMENT_RESOLVER: &str = "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver";
/// `Symfony\Component\HttpKernel\ControllerMetadata\ArgumentMetadataFactory`.
pub const ARGUMENT_METADATA_FACTORY: &str =
    "Symfony\\Component\\HttpKernel\\ControllerMetadata\\ArgumentMetadataFactory";
/// `Symfony\Component\HttpKernel\Controller\ArgumentResolver\DateTimeValueResolver`.
pub const DATE_TIME_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\DateTimeValueResolver";
/// `Symfony\Component\HttpKernel\Controller\ArgumentResolver\UidValueResolver`.
pub const UID_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UidValueResolver";
/// `Symfony\Component\ErrorHandler\ErrorRenderer\HtmlErrorRenderer`.
pub const HTML_ERROR_RENDERER: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer";
/// `CliErrorRenderer::class`.
pub const CLI_ERROR_RENDERER: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\CliErrorRenderer";
/// `Symfony\Component\ErrorHandler\ErrorRenderer\ErrorRendererInterface`.
pub const ERROR_RENDERER_INTERFACE: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\ErrorRendererInterface";
/// `Symfony\Component\ErrorHandler\ErrorRenderer\FileLinkFormatter`.
pub const FILE_LINK_FORMATTER: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\FileLinkFormatter";

/// The constructor's argument at `position` or named `name`; `null` when
/// it is not given.
pub fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// The object a PHP value holds, as the `Arc` that shares it.
pub fn arc_of<T: PhpObject>(value: &Value) -> Option<Arc<T>> {
    let Value::Object(object) = value else {
        return None;
    };
    let any: Arc<dyn std::any::Any + Send + Sync> = object.clone();
    any.downcast::<T>().ok()
}

/// A throwable as the container's error: its class and message.
pub fn container_error(e: &Throwable) -> Error {
    Error::new(
        ErrorKind::Other(class_of(e.as_ref()).to_owned()),
        e.to_string(),
    )
}

/// A container's error as a throwable.
fn throwable(e: Error) -> Throwable {
    Arc::new(e)
}

/// `TypeError`: the argument is not of the type the constructor
/// declares.
pub(crate) fn type_error(
    class: &str,
    position: i64,
    name: &str,
    type_name: &str,
    given: &Value,
) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{class}::__construct(): Argument #{} (${name}) must be of type {type_name}, {} given",
            position + 1,
            given.debug_type()
        ),
    )
}

fn string(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

fn string_keys(value: &Value) -> Vec<String> {
    value.as_array().map_or_else(Vec::new, |array| {
        array
            .iter()
            .map(|(key, _)| String::from_utf8_lossy(&key.bytes()).into_owned())
            .collect()
    })
}

/// The class's metadata in `registry` (recorded from PHP) or a new one,
/// with `constructor`.
pub(crate) fn add(
    registry: &mut ClassRegistry,
    class: &str,
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the static method `name` of `class`,
/// implemented by `f`.
pub fn add_static(
    registry: &mut ClassRegistry,
    class: &str,
    name: &str,
    f: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let mut metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone());
    let implementation = MethodMetadata::default()
        .with_implementation(f)
        .implementation;
    match metadata
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case(name))
    {
        Some(method) => method.implementation = implementation,
        None => metadata.methods.push(MethodMetadata {
            implementation,
            ..MethodMetadata::public(name).with_static(true)
        }),
    }
    registry.add_class(metadata);
}

fn subscriber(listener: impl EventSubscriber + 'static) -> Value {
    CallableObject::subscriber(Arc::new(listener)).into_value()
}

/// `Symfony\Contracts\Service\ResetInterface`.
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

/// The PSR-11 container a value holds: a `ServiceLocator` or a
/// `Container`.
fn psr_container_of(value: &Value) -> Option<Arc<dyn psr_container::ContainerInterface>> {
    if let Some(locator) = arc_of::<ServiceLocator>(value) {
        return Some(locator);
    }
    arc_of::<symfony_dependency_injection::container::Container>(value)
        .map(|container| container as Arc<dyn psr_container::ContainerInterface>)
}

/// A throwable as the class, message and code a PHP caller sees.
fn thrown(error: &Throwable) -> Thrown {
    let class = class_of(error.as_ref());
    Thrown::new(class, error.to_string(), 0)
}

/// The `TypeError` of a first argument, which has the name and the type of
/// `wanted`.
fn wrong_argument(class: &str, method: &str, wanted: (&str, &str), given: &Value) -> Thrown {
    let (name, type_name) = wanted;
    let given = given.debug_type();
    let message = format!(
        "{class}::{method}(): Argument #1 (${name}) must be of type {type_name}, {given} given"
    );
    Thrown::new("TypeError", message, 0)
}

fn logger(value: &Value) -> Option<Arc<dyn LoggerInterface>> {
    logger_of(value)
}

fn request_stack(value: &Value) -> RequestStack {
    RequestStackObject::stack(value).unwrap_or_default()
}

// ---------------------------------------------------------------------
// The container as the controller resolver reads it.

/// The service container as a `Symfony\Component\DependencyInjection\Container`,
/// held as a service holds it: it holds the controller resolver.
struct ResolverContainer(ServiceContainer);

impl psr_container::ContainerInterface for ResolverContainer {
    fn get(&self, id: &[u8]) -> std::result::Result<Value, psr_container::Throwable> {
        let id = String::from_utf8_lossy(id);
        let Some(container) = self.0.upgrade() else {
            return Err(Arc::new(Error::logic(
                "The container this service was created by is gone.",
            )));
        };
        match container.get(&id, InvalidBehavior::Exception) {
            Ok(value) => Ok(value.unwrap_or_default()),
            Err(e) => Err(Arc::new(e)),
        }
    }

    fn has(&self, id: &[u8]) -> bool {
        let container = self.0.upgrade();
        container.is_some_and(|c| std::str::from_utf8(id).is_ok_and(|id| c.has(id)))
    }
}

impl DependencyInjectionContainer for ResolverContainer {
    fn get_removed_ids(&self) -> PhpArray {
        let mut ids = PhpArray::new();
        let container = self.0.upgrade();
        for id in container.map_or_else(Vec::new, |c| c.get_removed_ids()) {
            ids.insert(id.as_str(), Value::Bool(true));
        }
        ids
    }
}

// ---------------------------------------------------------------------
// Controller resolver.

/// `TraceableControllerResolver::class`.
const TRACEABLE_CONTROLLER_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\TraceableControllerResolver";

/// `TraceableArgumentResolver::class`.
const TRACEABLE_ARGUMENT_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\TraceableArgumentResolver";

/// A controller resolver service: `controller_resolver`.
pub struct ControllerResolverObject {
    class: String,
    resolver: Arc<RwLock<ControllerResolver>>,
    /// The stopwatch of a `TraceableControllerResolver` over the resolver
    /// (`debug.controller_resolver`).
    stopwatch: Option<Arc<symfony_stopwatch::Stopwatch>>,
}

impl std::fmt::Debug for ControllerResolverObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ControllerResolverObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl ControllerResolverObject {
    /// The resolver as an object of `class`.
    pub fn value(class: impl Into<String>, resolver: ControllerResolver) -> Value {
        Value::new_object(Self {
            class: class.into(),
            resolver: Arc::new(RwLock::new(resolver)),
            stopwatch: None,
        })
    }

    /// `new TraceableControllerResolver($this, $stopwatch)`: the same
    /// resolver, its `getController()` timed as the
    /// `controller.get_callable` stopwatch event.
    pub fn traceable(&self, stopwatch: Arc<symfony_stopwatch::Stopwatch>) -> Value {
        Value::new_object(Self {
            class: TRACEABLE_CONTROLLER_RESOLVER.to_owned(),
            resolver: Arc::clone(&self.resolver),
            stopwatch: Some(stopwatch),
        })
    }

    /// `allowControllers($types, $attributes)`.
    pub fn allow_controllers(&self, types: &[PhpString], attributes: &[PhpString]) {
        self.resolver
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .allow_controllers(types.iter().cloned(), attributes.iter().cloned());
    }

    /// `getController($request)` as PHP-style code calls it: the callable,
    /// or `false` without a controller.
    fn controller_by_name(&self, arguments: &[Value]) -> std::result::Result<Value, Thrown> {
        let Some(request) = arguments.first().and_then(as_request) else {
            let given = arguments.first().unwrap_or(&Value::Null);
            return Err(wrong_argument(
                &self.class,
                "getController",
                ("request", REQUEST_CLASS),
                given,
            ));
        };
        let controller = self.get_controller(&request).map_err(|e| thrown(&e))?;
        Ok(controller
            .and_then(|controller| controller.callable().cloned())
            .unwrap_or(Value::Bool(false)))
    }
}

impl PhpObject for ControllerResolverObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            self.class.as_str(),
            CONTAINER_CONTROLLER_RESOLVER,
            TRACEABLE_CONTROLLER_RESOLVER,
            "Symfony\\Component\\HttpKernel\\Controller\\ControllerResolver",
            "Symfony\\Component\\HttpKernel\\Controller\\ControllerResolverInterface",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        vec!["getController".to_owned(), "allowControllers".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("getController") {
            return Some(self.controller_by_name(arguments));
        }
        if !name.eq_ignore_ascii_case("allowControllers") {
            return None;
        }
        let list = |i: usize| -> Vec<PhpString> {
            arguments
                .get(i)
                .and_then(Value::as_array)
                .map_or_else(Vec::new, |a| a.iter().map(|(_, v)| string(v)).collect())
        };
        self.allow_controllers(&list(0), &list(1));
        Some(Ok(Value::Null))
    }
}

impl ControllerResolverInterface for ControllerResolverObject {
    fn get_controller(
        &self,
        request: &RequestHandle,
    ) -> std::result::Result<Option<Controller>, Throwable> {
        let resolver = self.resolver.read().unwrap_or_else(PoisonError::into_inner);
        match &self.stopwatch {
            Some(stopwatch) => {
                crate::traceable_controller_resolver::TraceableControllerResolver::time(
                    stopwatch,
                    || resolver.get_controller(request),
                )
            }
            None => resolver.get_controller(request),
        }
    }
}

/// `new ContainerControllerResolver($container, $logger)` as an object of
/// `class` (`FrameworkBundle`'s `ControllerResolver` is one), over the
/// thread's declared program.
///
/// # Errors
///
/// The first argument is not a container.
pub fn controller_resolver(class: &str, arguments: &PhpArray) -> Result<Value> {
    controller_resolver_with(class, arguments, program::current().classes, None)
}

/// [`controller_resolver`] of a subclass that overrides
/// `instantiateController()`: `hook` makes the override from the
/// container argument. The controllers are those of `classes`.
///
/// # Errors
///
/// The first argument is not a container.
pub fn controller_resolver_with(
    class: &str,
    arguments: &PhpArray,
    classes: Arc<Program>,
    hook: Option<&dyn Fn(&Value) -> crate::controller_resolver::InstantiateHook>,
) -> Result<Value> {
    let container = argument(arguments, 0, "container");
    let Some(protected) = ServiceContainer::from_value(&container) else {
        return Err(type_error(
            class,
            0,
            "container",
            "Psr\\Container\\ContainerInterface",
            &container,
        ));
    };
    let mut resolver = ContainerControllerResolver::new(
        ControllerContainer::DependencyInjection(Arc::new(ResolverContainer(protected))),
        classes,
        logger(&argument(arguments, 1, "logger")),
    );
    if let Some(hook) = hook {
        resolver = resolver.with_instantiate_hook(hook(&container));
    }
    Ok(ControllerResolverObject::value(
        class,
        resolver.into_inner(),
    ))
}

// ---------------------------------------------------------------------
// Argument resolvers.

/// A value resolver service.
pub struct ValueResolverObject(pub Arc<dyn ValueResolverInterface>);

impl std::fmt::Debug for ValueResolverObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ValueResolverObject")
            .field(&self.0.class())
            .finish()
    }
}

impl ValueResolverObject {
    /// The resolver as a PHP value.
    pub fn value(resolver: impl ValueResolverInterface + 'static) -> Value {
        Value::new_object(Self(Arc::new(resolver)))
    }

    /// The resolver a PHP value holds, if it is one.
    pub fn of(value: &Value) -> Option<Arc<dyn ValueResolverInterface>> {
        if let Some(object) = value.as_object()?.downcast_ref::<Self>() {
            return Some(Arc::clone(&object.0));
        }
        // a value resolver that is also an event subscriber
        let callable = symfony_event_dispatcher::dependency_injection::callable_of(value)?;
        if let Some(resolver) = callable
            .downcast_ref::<crate::request_payload_value_resolver::RequestPayloadValueResolver>(
        ) {
            return Some(Arc::new(resolver.clone()));
        }
        if let Some(resolver) = callable.downcast_ref::<LockValueResolver>() {
            return Some(Arc::new(resolver.clone()));
        }
        if let Some(resolver) = callable.downcast_ref::<RateLimitValueResolver>() {
            return Some(Arc::new(resolver.clone()));
        }
        if let Some(resolver) = callable.downcast_ref::<SubscribingValueResolver>() {
            return Some(Arc::clone(&resolver.resolver));
        }
        callable
            .downcast_ref::<UnportedRequestPayloadValueResolver>()
            .map(|resolver| Arc::new(*resolver) as Arc<dyn ValueResolverInterface>)
    }
}

impl PhpObject for ValueResolverObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.0.class().eq_ignore_ascii_case(class)
            || class.eq_ignore_ascii_case(
                "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface",
            )
    }
}

/// An application's value resolver that is also an event subscriber, such
/// as one that decorates `argument_resolver.request_payload`: as a
/// service it is `CallableObject::subscriber(Arc::new(SubscribingValueResolver::new(...)))`.
pub struct SubscribingValueResolver {
    resolver: Arc<dyn ValueResolverInterface>,
    subscriber: Arc<dyn EventSubscriber>,
}

impl SubscribingValueResolver {
    /// The two sides of `resolver`.
    pub fn new<R: ValueResolverInterface + EventSubscriber + 'static>(resolver: Arc<R>) -> Self {
        Self {
            resolver: Arc::clone(&resolver) as Arc<dyn ValueResolverInterface>,
            subscriber: resolver,
        }
    }
}

impl std::fmt::Debug for SubscribingValueResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SubscribingValueResolver")
            .field(&self.resolver.class())
            .finish()
    }
}

impl symfony_event_dispatcher::Callable for SubscribingValueResolver {
    fn class(&self) -> &'static str {
        self.subscriber.class()
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn symfony_event_dispatcher::EventObject,
        event_name: &str,
        dispatcher: &dyn symfony_event_dispatcher::EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        self.subscriber.call(method, event, event_name, dispatcher)
    }
}

impl EventSubscriber for SubscribingValueResolver {
    fn subscribed_events(&self) -> Vec<(&'static str, symfony_event_dispatcher::Subscription)> {
        self.subscriber.subscribed_events()
    }
}

/// `RequestPayloadValueResolver::class`.
pub const REQUEST_PAYLOAD_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestPayloadValueResolver";

/// The attributes `RequestPayloadValueResolver` maps.
const REQUEST_PAYLOAD_ATTRIBUTES: [&str; 3] = [
    "Symfony\\Component\\HttpKernel\\Attribute\\MapQueryString",
    "Symfony\\Component\\HttpKernel\\Attribute\\MapRequestPayload",
    "Symfony\\Component\\HttpKernel\\Attribute\\MapUploadedFile",
];

/// `RequestPayloadValueResolver` (`FrameworkBundle`'s
/// `argument_resolver.request_payload` once the serializer is installed),
/// not ported: an argument with `#[MapQueryString]`,
/// `#[MapRequestPayload]` or `#[MapUploadedFile]` is a `LogicException`;
/// any other argument is not its to resolve, so its
/// `onKernelControllerArguments()` has no payload to map.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnportedRequestPayloadValueResolver;

impl ValueResolverInterface for UnportedRequestPayloadValueResolver {
    fn class(&self) -> &str {
        REQUEST_PAYLOAD_VALUE_RESOLVER
    }

    fn resolve(
        &self,
        _request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> std::result::Result<Vec<Value>, Throwable> {
        let mapped = REQUEST_PAYLOAD_ATTRIBUTES.iter().any(|attribute| {
            !argument
                .get_attributes_of_type(attribute, ArgumentMetadata::IS_INSTANCEOF)
                .is_empty()
        });
        if !mapped {
            return Ok(Vec::new());
        }
        Err(PhpException::new(
            PhpClass::LogicException,
            format!(
                "{REQUEST_PAYLOAD_VALUE_RESOLVER} is not ported: the argument \"${}\" cannot be resolved.",
                argument.get_name()
            ),
        )
        .throwable())
    }
}

impl symfony_event_dispatcher::Callable for UnportedRequestPayloadValueResolver {
    fn class(&self) -> &'static str {
        REQUEST_PAYLOAD_VALUE_RESOLVER
    }

    fn call(
        &self,
        method: &str,
        _event: &mut dyn symfony_event_dispatcher::EventObject,
        _event_name: &str,
        _dispatcher: &dyn symfony_event_dispatcher::EventDispatcherInterface,
    ) -> std::result::Result<(), symfony_event_dispatcher::Throwable> {
        if method.eq_ignore_ascii_case("onKernelControllerArguments") {
            // `resolve()` gives no payload placeholders to map
            return Ok(());
        }
        Err(symfony_event_dispatcher::UndefinedMethod::error(
            REQUEST_PAYLOAD_VALUE_RESOLVER,
            method,
        ))
    }
}

impl EventSubscriber for UnportedRequestPayloadValueResolver {
    fn subscribed_events(&self) -> Vec<(&'static str, symfony_event_dispatcher::Subscription)> {
        vec![(
            crate::http_kernel::KernelEvents::CONTROLLER_ARGUMENTS,
            symfony_event_dispatcher::Subscription::Prioritized(
                "onKernelControllerArguments",
                -10100,
            ),
        )]
    }
}

/// A `clock` service object as the clock `DateTimeValueResolver` takes:
/// `now()` is the object's `now` method.
#[derive(Debug)]
pub struct ValueClock(Value);

impl ValueClock {
    /// The clock of a `Psr\Clock\ClockInterface` object that has a
    /// `now` method; `None` for `null` or another value.
    pub fn of(value: &Value) -> Option<Self> {
        let Value::Object(object) = value else {
            return None;
        };
        (object.instance_of("Psr\\Clock\\ClockInterface")
            && object
                .methods()
                .iter()
                .any(|m| m.eq_ignore_ascii_case("now")))
        .then(|| Self(value.clone()))
    }
}

impl symfony_clock::PsrClockInterface for ValueClock {
    /// The date `now()` returns; the system time if it returns no date.
    fn now(&self) -> php2rs_compatibility_tools::date::DateTimeImmutable {
        self.0
            .as_object()
            .and_then(|object| object.call_method("now", &[]))
            .and_then(std::result::Result::ok)
            .and_then(|now| php2rs_compatibility_tools::date::object::date_of(&now))
            .unwrap_or_else(php2rs_compatibility_tools::date::DateTimeImmutable::now)
    }
}

/// An argument metadata factory service.
pub struct ArgumentMetadataFactoryObject(pub Arc<dyn ArgumentMetadataFactoryInterface>);

impl std::fmt::Debug for ArgumentMetadataFactoryObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ArgumentMetadataFactoryObject")
    }
}

impl PhpObject for ArgumentMetadataFactoryObject {
    fn class(&self) -> &str {
        ARGUMENT_METADATA_FACTORY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(ARGUMENT_METADATA_FACTORY)
            || class.eq_ignore_ascii_case(
                "Symfony\\Component\\HttpKernel\\ControllerMetadata\\ArgumentMetadataFactoryInterface",
            )
    }
}

/// An argument resolver service: `argument_resolver`.
#[derive(Clone)]
pub struct ArgumentResolverObject(pub Arc<dyn ArgumentResolverInterface>);

impl std::fmt::Debug for ArgumentResolverObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ArgumentResolverObject")
    }
}

impl PhpObject for ArgumentResolverObject {
    fn class(&self) -> &str {
        ARGUMENT_RESOLVER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(ARGUMENT_RESOLVER)
            || class.eq_ignore_ascii_case(
                "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolverInterface",
            )
    }
}

/// The entries of an iterable argument (a `RewindableGenerator` or an
/// array), with their keys.
pub(crate) fn iterable_entries(value: &Value) -> Result<Vec<(Key, Value)>> {
    let mut entries = Vec::new();
    if let Some(generator) =
        symfony_dependency_injection::object::downcast::<RewindableGenerator>(value)
    {
        for pair in generator.get_iterator() {
            let (key, service) = pair?;
            let key = match key {
                Value::Int(i) => Key::Int(i),
                key => Key::from_bytes(key.to_php_string().unwrap_or_default().as_bytes()),
            };
            entries.push((key, service));
        }
    } else if let Some(array) = value.as_array() {
        entries.extend(array.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    Ok(entries)
}

/// The value resolvers of an iterable argument (a `RewindableGenerator`
/// or an array), with their keys: a string key names the resolver.
fn value_resolvers(value: &Value) -> Result<Resolvers> {
    let mut pairs = Vec::new();
    if let Some(generator) =
        symfony_dependency_injection::object::downcast::<RewindableGenerator>(value)
    {
        for pair in generator.get_iterator() {
            pairs.push(pair?);
        }
    } else if let Some(array) = value.as_array() {
        for (key, resolver) in array.iter() {
            let key = match key {
                Key::Int(i) => Value::Int(*i),
                Key::Str(s) => Value::String(s.clone()),
            };
            pairs.push((key, resolver.clone()));
        }
    }
    pairs
        .into_iter()
        .map(|(key, resolver)| value_resolver_entry(key, &resolver))
        .collect()
}

/// One value resolver of an iterable, with its name (a string key).
fn value_resolver_entry(key: Value, resolver: &Value) -> Result<ResolverEntry> {
    // a lazy service's proxy: its real instance, made now
    let resolver = initialize_lazy_object(resolver)?;
    let Some(resolver) = ValueResolverObject::of(&resolver) else {
        return Err(Error::new(
            ErrorKind::Other("TypeError".to_owned()),
            format!(
                "{ARGUMENT_RESOLVER}::getArguments(): a value resolver must implement ValueResolverInterface, {} given",
                resolver.debug_type()
            ),
        ));
    };
    let name = match key {
        Value::String(name) => Some(String::from_utf8_lossy(name.as_bytes()).into_owned()),
        _ => None,
    };
    Ok((name, resolver))
}

/// The named resolvers of a `ServiceLocator` argument, made when asked
/// for.
fn named_resolvers(value: &Value) -> Option<NamedResolvers> {
    let locator = arc_of::<ServiceLocator>(value)?;
    let factories = locator
        .get_provided_services()
        .into_iter()
        .map(|(name, _)| {
            let locator = Arc::clone(&locator);
            let id = name.clone();
            let factory: ResolverFactory = Arc::new(move || {
                let value = locator.get(&id).map_err(throwable)?;
                let value = initialize_lazy_object(&value).map_err(throwable)?;
                ValueResolverObject::of(&value).ok_or_else(|| {
                    PhpException::new(
                        PhpClass::Error,
                        format!(
                            "The value resolver \"{id}\" is not a ValueResolverInterface: {} given.",
                            value.debug_type()
                        ),
                    )
                    .throwable()
                })
            });
            (name, factory)
        });
    Some(NamedResolvers::lazy_locator(factories))
}

/// `Symfony\Component\HttpKernel\Controller\ValueResolverInterface`.
const VALUE_RESOLVER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface";

/// A value resolver with its name (a string key of its iterable).
type ResolverEntry = (Option<String>, Arc<dyn ValueResolverInterface>);

/// The value resolvers of the container's iterator, made one at a time
/// in their order as the argument resolver reaches them, as PHP's
/// `foreach` over the iterator makes them.
struct ResolverRun {
    /// The container's `RewindableGenerator`.
    resolvers: Value,
    made: Mutex<Vec<ResolverEntry>>,
}

impl ResolverRun {
    /// The resolver at `index`, made now (with those before it) if it is
    /// not made yet.
    fn get(&self, index: usize) -> std::result::Result<ResolverEntry, Throwable> {
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = made.get(index) {
            return Ok(entry.clone());
        }
        let Some(generator) =
            symfony_dependency_injection::object::downcast::<RewindableGenerator>(&self.resolvers)
        else {
            return Err(PhpException::new(
                PhpClass::LogicException,
                "The value resolvers are not the container's iterator.",
            )
            .throwable());
        };
        for (position, pair) in generator.get_iterator().enumerate() {
            if position < made.len() {
                continue;
            }
            let (key, resolver) = pair.map_err(throwable)?;
            made.push(value_resolver_entry(key, &resolver).map_err(throwable)?);
            if position == index {
                break;
            }
        }
        made.get(index).cloned().ok_or_else(|| {
            PhpException::new(
                PhpClass::LogicException,
                format!("The value resolver iterator has no element {index}."),
            )
            .throwable()
        })
    }
}

/// The value resolver at `index` of a [`ResolverRun`], made on first use.
struct LazyValueResolver {
    run: Arc<ResolverRun>,
    index: usize,
    made: OnceLock<ResolverEntry>,
}

impl LazyValueResolver {
    fn made(&self) -> std::result::Result<&ResolverEntry, Throwable> {
        if let Some(made) = self.made.get() {
            return Ok(made);
        }
        let entry = self.run.get(self.index)?;
        Ok(self.made.get_or_init(|| entry))
    }
}

impl ValueResolverInterface for LazyValueResolver {
    fn class(&self) -> &str {
        self.made()
            .map_or(VALUE_RESOLVER_INTERFACE, |(_, r)| r.class())
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> std::result::Result<Vec<Value>, Throwable> {
        self.made()?.1.resolve(request, argument)
    }

    fn key_name(&self) -> Option<String> {
        let (name, resolver) = self.made().ok()?;
        name.clone().or_else(|| resolver.key_name())
    }
}

/// `new ArgumentResolver($argumentMetadataFactory,
/// $argumentValueResolvers, $namedResolvers)` from the container's
/// arguments, made on first use: the container gives the value resolvers
/// as an iterator, which it cannot run while it creates a service; each
/// resolver of the iterator is made when the argument resolver reaches
/// it.
struct LazyArgumentResolver {
    factory: Option<Arc<dyn ArgumentMetadataFactoryInterface>>,
    resolvers: Value,
    named: Option<NamedResolvers>,
    resolver: std::sync::OnceLock<ArgumentResolver>,
}

impl LazyArgumentResolver {
    fn resolver(&self) -> std::result::Result<&ArgumentResolver, Throwable> {
        if let Some(resolver) = self.resolver.get() {
            return Ok(resolver);
        }
        let resolvers = match symfony_dependency_injection::object::downcast::<RewindableGenerator>(
            &self.resolvers,
        ) {
            Some(generator) => {
                let count =
                    usize::try_from(generator.count().map_err(throwable)?).unwrap_or_default();
                let run = Arc::new(ResolverRun {
                    resolvers: self.resolvers.clone(),
                    made: Mutex::new(Vec::new()),
                });
                (0..count)
                    .map(|index| {
                        (
                            None,
                            Arc::new(LazyValueResolver {
                                run: Arc::clone(&run),
                                index,
                                made: OnceLock::new(),
                            }) as Arc<dyn ValueResolverInterface>,
                        )
                    })
                    .collect()
            }
            None => value_resolvers(&self.resolvers).map_err(throwable)?,
        };
        Ok(self.resolver.get_or_init(|| {
            ArgumentResolver::new(self.factory.clone(), resolvers, self.named.clone())
        }))
    }
}

impl ArgumentResolverInterface for LazyArgumentResolver {
    fn get_arguments(
        &self,
        request: &RequestHandle,
        controller: &Controller,
        reflector: &[Parameter],
    ) -> std::result::Result<Vec<Value>, Throwable> {
        // PHP iterates the value resolvers once per argument: a
        // controller without arguments leaves their services uncreated.
        let has_arguments = match &self.factory {
            Some(factory) => !factory
                .create_argument_metadata(controller, Some(reflector))
                .is_empty(),
            None => !ArgumentMetadataFactory
                .create_argument_metadata(controller, Some(reflector))
                .is_empty(),
        };
        if !has_arguments {
            return Ok(Vec::new());
        }
        self.resolver()?
            .get_arguments(request, controller, Some(reflector))
    }
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "the container calls constructors and factories as fallible"
)]
fn argument_resolver(arguments: &PhpArray) -> Result<Value> {
    let factory = argument(arguments, 0, "argumentMetadataFactory");
    let factory = factory
        .as_object()
        .and_then(|o| o.downcast_ref::<ArgumentMetadataFactoryObject>())
        .map(|f| Arc::clone(&f.0));
    let resolver = LazyArgumentResolver {
        factory,
        resolvers: argument(arguments, 1, "argumentValueResolvers"),
        named: named_resolvers(&argument(arguments, 2, "namedResolvers")),
        resolver: std::sync::OnceLock::new(),
    };
    Ok(Value::new_object(ArgumentResolverObject(Arc::new(
        resolver,
    ))))
}

// ---------------------------------------------------------------------
// The router as the locale listener reads it.

/// A `RequestContextAwareInterface` service: its `getContext()` at each
/// use; a new context when it gives none.
struct ContextAware(Value);

impl RequestContextAwareInterface for ContextAware {
    fn get_context(&self) -> Handle<RequestContext> {
        let context = self.0.as_object().and_then(|object| {
            object
                .call_method("getContext", &[])
                .and_then(std::result::Result::ok)
        });
        context
            .as_ref()
            .and_then(RequestContextObject::of)
            .map_or_else(|| Handle::new(RequestContext::default()), |c| c.handle())
    }
}

// ---------------------------------------------------------------------
// Error controller and renderer.

/// An error renderer service.
pub struct ErrorRendererObject {
    class: String,
    renderer: Arc<dyn ErrorRendererInterface + Send + Sync>,
    /// The renderer when it is an `HtmlErrorRenderer` (its `getBody()` and
    /// `getStylesheet()`).
    html: Option<Arc<HtmlErrorRenderer>>,
}

impl std::fmt::Debug for ErrorRendererObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ErrorRendererObject")
            .field(&self.class)
            .finish()
    }
}

impl ErrorRendererObject {
    /// The renderer as an object of `class`.
    pub fn value(
        class: impl Into<String>,
        renderer: Arc<dyn ErrorRendererInterface + Send + Sync>,
    ) -> Value {
        Value::new_object(Self {
            class: class.into(),
            renderer,
            html: None,
        })
    }

    /// An `HtmlErrorRenderer` of `class` (it or a subclass).
    pub fn html_value(class: impl Into<String>, renderer: Arc<HtmlErrorRenderer>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            renderer: Arc::clone(&renderer) as Arc<dyn ErrorRendererInterface + Send + Sync>,
            html: Some(renderer),
        })
    }

    /// The `HtmlErrorRenderer` a PHP value holds, if it is one.
    pub fn html_of(value: &Value) -> Option<Arc<HtmlErrorRenderer>> {
        value
            .as_object()?
            .downcast_ref::<Self>()?
            .html
            .as_ref()
            .map(Arc::clone)
    }

    /// The renderer a PHP value holds, if it is one; a PHP object with the
    /// interface is an application's own.
    pub fn of(value: &Value) -> Option<Arc<dyn ErrorRendererInterface + Send + Sync>> {
        let object = value.as_object()?;
        if let Some(known) = object.downcast_ref::<Self>() {
            return Some(Arc::clone(&known.renderer));
        }
        let is_renderer = object.instance_of(ERROR_RENDERER_INTERFACE);
        is_renderer.then(|| Arc::new(PhpErrorRenderer(Arc::clone(object))) as _)
    }

    /// `render($exception)` with the arguments of PHP-style code.
    fn render(&self, arguments: &[Value]) -> std::result::Result<Value, Thrown> {
        let given = arguments.first().unwrap_or(&Value::Null);
        let Some(throwable) = throwable_of(given) else {
            let message = format!(
                "{}::render(): Argument #1 ($exception) must be of type Throwable, {} given",
                self.class,
                given.debug_type()
            );
            return Err(Thrown::new("TypeError", message, 0));
        };
        let rendered = self.renderer.render(&ErrorView(&*throwable));
        rendered
            .map(FlattenExceptionObject::value)
            .map_err(|error| crate::exception::to_thrown(&*error))
    }
}

impl PhpObject for ErrorRendererObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.eq_ignore_ascii_case(class)
            || class.eq_ignore_ascii_case(ERROR_RENDERER_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        vec!["render".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("render")
            .then(|| self.render(arguments))
    }
}

/// The `debug.file_link_formatter` service.
#[derive(Debug, Clone)]
pub struct FileLinkFormatterObject(pub FileLinkFormatter);

impl PhpObject for FileLinkFormatterObject {
    fn class(&self) -> &str {
        FILE_LINK_FORMATTER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new FileLinkFormatter($fileLinkFormat, $requestStack, $baseDir)`:
/// `$urlFormat` (a router's URL) is not ported.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the container calls constructors and factories as fallible"
)]
fn file_link_formatter(arguments: &PhpArray) -> Result<Value> {
    let format = argument(arguments, 0, "fileLinkFormat");
    let format = match &format {
        Value::Null | Value::Bool(false) => None,
        Value::Array(parts) => Some(
            parts
                .iter()
                .map(|(_, p)| string(p).as_bytes().to_vec())
                .collect::<Vec<_>>()
                .join(&b'&'),
        ),
        other => Some(string(other).as_bytes().to_vec()),
    };
    let stack = argument(arguments, 1, "requestStack");
    let base_dir = argument(arguments, 2, "baseDir");
    let formatter = FileLinkFormatter::new(format.as_deref()).with_request(
        RequestStackObject::stack(&stack),
        (!base_dir.is_null()).then(|| string(&base_dir)),
        None,
    );
    Ok(Value::new_object(FileLinkFormatterObject(formatter)))
}

/// What gives an error renderer: a container's service closure.
pub type ErrorRendererFactory = Arc<
    dyn Fn() -> std::result::Result<Arc<dyn ErrorRendererInterface + Send + Sync>, Throwable>
        + Send
        + Sync,
>;

/// An error renderer made on first use: the container cannot call a
/// service closure while it creates a service, as
/// `RuntimeModeErrorRendererSelector::select()` does.
struct LazyErrorRenderer {
    factory: ErrorRendererFactory,
    renderer: std::sync::OnceLock<Arc<dyn ErrorRendererInterface + Send + Sync>>,
}

impl ErrorRendererInterface for LazyErrorRenderer {
    fn render(
        &self,
        exception: &dyn symfony_error_handler::Throwable,
    ) -> std::result::Result<symfony_error_handler::FlattenException, symfony_error_handler::Error>
    {
        let renderer = if let Some(renderer) = self.renderer.get() {
            renderer
        } else {
            let renderer = (self.factory)()
                .map_err(|e| -> symfony_error_handler::Error { Box::new(ThrowableError(e)) })?;
            self.renderer.get_or_init(|| renderer)
        };
        renderer.render(exception)
    }
}

/// A shared throwable as the error-handler's boxed error.
#[derive(Debug)]
struct ThrowableError(Throwable);

impl std::fmt::Display for ThrowableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for ThrowableError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.0.as_ref())
    }
}

/// An `ErrorRendererInterface` service that `factory` makes on first use.
pub fn lazy_error_renderer(factory: ErrorRendererFactory) -> Value {
    ErrorRendererObject::value(
        ERROR_RENDERER_INTERFACE,
        Arc::new(LazyErrorRenderer {
            factory,
            renderer: std::sync::OnceLock::new(),
        }),
    )
}

/// A closure that `HtmlErrorRenderer` reads: `isDebug()`'s or
/// `getAndCleanOutputBuffer()`'s.
#[derive(Clone)]
enum RendererClosure {
    Debug(Debug),
    OutputBuffer(OutputBuffer),
}

/// A `\Closure` the renderer's factories give.
#[derive(Clone)]
struct RendererClosureObject(RendererClosure);

impl std::fmt::Debug for RendererClosureObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Closure")
    }
}

impl PhpObject for RendererClosureObject {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The debug mode a `HtmlErrorRenderer::isDebug()` closure gives, for
/// another renderer that takes it (`SerializerErrorRenderer`'s `$debug`).
pub fn renderer_debug(value: &Value) -> Option<Debug> {
    match renderer_closure(value)? {
        RendererClosure::Debug(debug) => Some(debug),
        RendererClosure::OutputBuffer(_) => None,
    }
}

/// A `\Closure` that gives `debug`, as `HtmlErrorRenderer::isDebug()`
/// gives: for another class's `isDebug()` factory
/// (`TwigErrorRenderer`'s).
pub fn renderer_debug_value(debug: Debug) -> Value {
    Value::new_object(RendererClosureObject(RendererClosure::Debug(debug)))
}

fn renderer_closure(value: &Value) -> Option<RendererClosure> {
    value
        .as_object()?
        .downcast_ref::<RendererClosureObject>()
        .map(|c| c.0.clone())
}

fn html_error_renderer(arguments: &PhpArray) -> Result<Value> {
    let debug = match argument(arguments, 0, "debug") {
        value @ Value::Object(_) => match renderer_closure(&value) {
            Some(RendererClosure::Debug(debug)) => debug,
            _ => {
                return Err(type_error(
                    HTML_ERROR_RENDERER,
                    0,
                    "debug",
                    "Closure|bool",
                    &value,
                ));
            }
        },
        value => Debug::Bool(value.is_truthy()),
    };
    let charset = argument(arguments, 1, "charset");
    let charset = (!charset.is_null())
        .then(|| String::from_utf8_lossy(string(&charset).as_bytes()).into_owned());
    let project_dir = argument(arguments, 3, "projectDir");
    let project_dir = (!project_dir.is_null()).then(|| string(&project_dir));
    let output_buffer = match argument(arguments, 4, "outputBuffer") {
        value @ Value::Object(_) => match renderer_closure(&value) {
            Some(RendererClosure::OutputBuffer(buffer)) => buffer,
            _ => {
                return Err(type_error(
                    HTML_ERROR_RENDERER,
                    4,
                    "outputBuffer",
                    "Closure|string",
                    &value,
                ));
            }
        },
        value => OutputBuffer::String(string(&value)),
    };
    let file_link_format = argument(arguments, 2, "fileLinkFormat");
    let file_link_format = match &file_link_format {
        Value::Null => None,
        Value::Object(_) => match file_link_format
            .as_object()
            .and_then(|o| o.downcast_ref::<FileLinkFormatterObject>())
        {
            Some(formatter) => Some(formatter.0.clone()),
            None => {
                return Err(type_error(
                    HTML_ERROR_RENDERER,
                    2,
                    "fileLinkFormat",
                    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\FileLinkFormatter|string|null",
                    &file_link_format,
                ));
            }
        },
        other => Some(FileLinkFormatter::new(Some(string(other).as_bytes()))),
    };
    let mut renderer = HtmlErrorRenderer::new(debug);
    if let Some(formatter) = file_link_format {
        renderer = renderer.with_file_link_format(formatter);
    }
    // `$logger`: its logs tab shows only for a `DebugLoggerInterface`.
    let logger = crate::log::debug_logger_of(&argument(arguments, 5, "logger"))
        .map(|logger| Arc::new(ErrorPageLogger(logger)) as Arc<dyn DebugLogger>);
    let renderer = renderer
        .with_charset(charset.as_deref())
        .with_project_dir(project_dir)
        .with_output_buffer(output_buffer)
        .with_logger(logger);
    Ok(ErrorRendererObject::html_value(
        HTML_ERROR_RENDERER,
        Arc::new(renderer),
    ))
}

/// A debug logger as the logs of `HtmlErrorRenderer`'s page.
struct ErrorPageLogger(Arc<dyn crate::log::DebugLoggerInterface>);

impl DebugLogger for ErrorPageLogger {
    fn get_logs(&self) -> Vec<PhpArray> {
        self.0.get_logs(None)
    }

    fn count_errors(&self) -> i64 {
        self.0.count_errors(None)
    }
}

/// `HtmlErrorRenderer::isDebug($requestStack, $debug)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the container calls constructors and factories as fallible"
)]
fn html_error_renderer_is_debug(arguments: &PhpArray) -> Result<Value> {
    let stack = request_stack(&argument(arguments, 0, "requestStack"));
    let debug = argument(arguments, 1, "debug").is_truthy();
    Ok(Value::new_object(RendererClosureObject(
        RendererClosure::Debug(HtmlErrorRenderer::is_debug_for(stack, debug)),
    )))
}

/// `HtmlErrorRenderer::getAndCleanOutputBuffer($requestStack)`: no output
/// is buffered in this port, so the closure gives `''`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the container calls constructors and factories as fallible"
)]
fn html_error_renderer_output_buffer(_arguments: &PhpArray) -> Result<Value> {
    Ok(Value::new_object(RendererClosureObject(
        RendererClosure::OutputBuffer(OutputBuffer::Callable(Arc::new(PhpString::default))),
    )))
}

/// The `error_controller` service.
#[derive(Debug)]
pub struct ErrorControllerObject(pub ErrorController);

impl PhpObject for ErrorControllerObject {
    fn class(&self) -> &str {
        error_controller::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned(), "preview".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let answer = match name.to_ascii_lowercase().as_str() {
            "__invoke" => {
                let exception = arguments.first().unwrap_or(&Value::Null);
                throwable_of(exception)
                    .ok_or_else(|| {
                        let wanted = ("exception", "Throwable");
                        wrong_argument(self.class(), "__invoke", wanted, exception)
                    })
                    .and_then(|exception| {
                        let response = self.0.invoke(&exception).map_err(|e| thrown(&e))?;
                        Ok(Handle::new(response))
                    })
            }
            "preview" => {
                let request = arguments.first().unwrap_or(&Value::Null);
                as_request(request)
                    .ok_or_else(|| {
                        let wanted = ("request", REQUEST_CLASS);
                        wrong_argument(self.class(), "preview", wanted, request)
                    })
                    .and_then(|request| {
                        let code = arguments.get(1).map_or(0, ops::to_int);
                        self.0.preview(&request, code).map_err(|e| thrown(&e))
                    })
            }
            _ => return None,
        };
        Some(answer.map(ResponseObject::value))
    }
}

fn error_controller_of(this: &Value) -> std::result::Result<&ErrorController, Throwable> {
    this.as_object()
        .and_then(|o| o.downcast_ref::<ErrorControllerObject>())
        .map(|o| &o.0)
        .ok_or_else(|| {
            PhpException::new(
                PhpClass::Error,
                format!(
                    "{}::__invoke() needs an ErrorController object",
                    error_controller::CLASS
                ),
            )
            .throwable()
        })
}

/// Declares `ErrorController` (`__invoke(\Throwable $exception)`,
/// `preview(Request $request, int $code)`) in `classes`, for the
/// `error_controller` service; nothing when it is declared.
pub fn declare_classes(classes: &mut Program) {
    if classes.class(error_controller::CLASS.as_bytes()).is_some() {
        return;
    }
    let unbound = |name: &str| {
        let name = format!("{}::{name}", error_controller::CLASS);
        let message = format!("Non-static method {name}() cannot be called statically");
        Controller::new(move |_| {
            Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
        })
        .with_name(name)
    };
    let class = Class::new(error_controller::CLASS)
        .with_method(
            Method::new(
                "__invoke",
                unbound("__invoke")
                    .with_parameters([Parameter::new("exception").typed("Throwable")]),
            )
            .with_this(|this, arguments| {
                let controller = error_controller_of(this)?;
                let exception = arguments.first().and_then(throwable_of).ok_or_else(|| {
                    PhpException::new(
                        PhpClass::Error,
                        format!(
                            "{}::__invoke(): Argument #1 ($exception) must be of type Throwable",
                            error_controller::CLASS
                        ),
                    )
                    .throwable()
                })?;
                let response = controller.invoke(&exception)?;
                Ok(ControllerResult::Response(Handle::new(response)))
            }),
        )
        .with_method(
            Method::new(
                "preview",
                unbound("preview").with_parameters([
                    Parameter::new("request").typed(REQUEST_CLASS),
                    Parameter::new("code").typed("int"),
                ]),
            )
            .with_this(|this, arguments| {
                let controller = error_controller_of(this)?;
                let request = arguments.first().and_then(as_request).ok_or_else(|| {
                    PhpException::new(
                        PhpClass::Error,
                        format!(
                            "{}::preview(): Argument #1 ($request) must be of type {REQUEST_CLASS}",
                            error_controller::CLASS
                        ),
                    )
                    .throwable()
                })?;
                let code = arguments
                    .get(1)
                    .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
                controller
                    .preview(&request, code)
                    .map(ControllerResult::Response)
            }),
        );
    // The class is new and has no parent: declaring it cannot fail.
    let _ = classes.declare_class(class);
}

// ---------------------------------------------------------------------
// Listeners.

fn exceptions_mapping(value: &Value) -> Vec<(String, ExceptionMapping)> {
    let Some(array) = value.as_array() else {
        return Vec::new();
    };
    array
        .iter()
        .map(|(class, config)| {
            let get = |key: &str| {
                config
                    .as_array()
                    .and_then(|c| c.get(&Key::from(key)))
                    .filter(|v| !v.is_null())
                    .cloned()
            };
            let mapping = ExceptionMapping {
                log_level: get("log_level").and_then(|l| {
                    attribute::log_level(&String::from_utf8_lossy(string(&l).as_bytes()))
                }),
                status_code: get("status_code")
                    .map(|c| php2rs_compatibility_tools::value::ops::to_int(&c)),
                log_channel: get("log_channel")
                    .map(|c| String::from_utf8_lossy(string(&c).as_bytes()).into_owned()),
            };
            (
                String::from_utf8_lossy(&class.bytes()).into_owned(),
                mapping,
            )
        })
        .collect()
}

fn loggers(value: &Value) -> Vec<(String, Arc<dyn LoggerInterface>)> {
    let Some(array) = value.as_array() else {
        return Vec::new();
    };
    array
        .iter()
        .filter_map(|(channel, logger)| {
            logger_of(logger).map(|l| (String::from_utf8_lossy(&channel.bytes()).into_owned(), l))
        })
        .collect()
}

fn attributes_by_event(value: &Value) -> controller_attributes_listener::AttributesByEvent {
    let Some(array) = value.as_array() else {
        return Vec::new();
    };
    array
        .iter()
        .map(|(event, classes)| {
            (
                String::from_utf8_lossy(&event.bytes()).into_owned(),
                string_keys(classes),
            )
        })
        .collect()
}

/// Declares to `registry` the constructors of the `HttpKernel` services:
/// `HttpKernel`, `ContainerControllerResolver`, `ArgumentResolver` with
/// `ArgumentMetadataFactory` and the value resolvers, the kernel's event
/// subscribers (`ResponseListener`, `LocaleListener`, `LocaleAwareListener`, `SessionListener`,
/// `ValidateRequestListener`, `DisallowRobotsIndexingListener`,
/// `ErrorListener`, `CacheAttributeListener`,
/// `IsSignatureValidAttributeListener`, `ControllerAttributesListener`),
/// `ErrorController`,
/// and `HtmlErrorRenderer` with its two factories.
#[expect(clippy::too_many_lines, reason = "one registration per class")]
pub fn register_classes(registry: &mut ClassRegistry) {
    register_event_converter(event_object::with_value);
    register_event_reader(event_object::with_event);
    register_fragment_classes(registry);
    fragments::register_classes(registry);
    register_uri_signer_classes(registry);
    crate::as_controller_attribute_listener::register_classes(registry);
    crate::config::file_locator::register_classes(registry);
    crate::dependency_injection::services_resetter::register_classes(registry);
    crate::dependency_injection::resettable_service_pass::register_classes(registry);
    crate::profiler::services::register_classes(registry);
    error_handler_configurator::register_classes(registry);
    register_traceable_resolvers(registry);
    add(registry, HTTP_KERNEL, |arguments| {
        let dispatcher_value = argument(arguments, 0, "dispatcher");
        let dispatcher = dispatcher_of(&dispatcher_value).ok_or_else(|| {
            type_error(
                HTTP_KERNEL,
                0,
                "dispatcher",
                "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface",
                &dispatcher_value,
            )
        })?;
        let resolver_value = argument(arguments, 1, "resolver");
        let resolver = arc_of::<ControllerResolverObject>(&resolver_value).ok_or_else(|| {
            type_error(
                HTTP_KERNEL,
                1,
                "resolver",
                "Symfony\\Component\\HttpKernel\\Controller\\ControllerResolverInterface",
                &resolver_value,
            )
        })?;
        let stack = argument(arguments, 2, "requestStack");
        let argument_resolver_value = argument(arguments, 3, "argumentResolver");
        let argument_resolver: Arc<dyn ArgumentResolverInterface> = match argument_resolver_value
            .as_object()
            .and_then(|o| o.downcast_ref::<ArgumentResolverObject>())
        {
            Some(object) => Arc::clone(&object.0),
            None if argument_resolver_value.is_null() => Arc::new(ArgumentResolver::default()),
            None => {
                return Err(type_error(
                    HTTP_KERNEL,
                    3,
                    "argumentResolver",
                    "?Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolverInterface",
                    &argument_resolver_value,
                ));
            }
        };
        let kernel = HttpKernel::new(
            dispatcher,
            resolver,
            Options {
                request_stack: RequestStackObject::stack(&stack),
                argument_resolver,
                handle_all_throwables: argument(arguments, 4, "handleAllThrowables").is_truthy(),
            },
        );
        Ok(HttpKernelObject::terminable(HTTP_KERNEL, kernel).into_value())
    });
    add(registry, CONTAINER_CONTROLLER_RESOLVER, |arguments| {
        controller_resolver(CONTAINER_CONTROLLER_RESOLVER, arguments)
    });
    add(registry, ARGUMENT_METADATA_FACTORY, |_| {
        Ok(Value::new_object(ArgumentMetadataFactoryObject(Arc::new(
            ArgumentMetadataFactory,
        ))))
    });
    add(registry, ARGUMENT_RESOLVER, argument_resolver);
    add(registry, RequestAttributeValueResolver::CLASS, |_| {
        Ok(ValueResolverObject::value(RequestAttributeValueResolver))
    });
    add(registry, RequestValueResolver::CLASS, |_| {
        Ok(ValueResolverObject::value(RequestValueResolver))
    });
    add(registry, SessionValueResolver::CLASS, |_| {
        Ok(ValueResolverObject::value(SessionValueResolver))
    });
    add(registry, DefaultValueResolver::CLASS, |_| {
        Ok(ValueResolverObject::value(DefaultValueResolver))
    });
    add(registry, VariadicValueResolver::CLASS, |_| {
        Ok(ValueResolverObject::value(VariadicValueResolver))
    });
    add(registry, BackedEnumValueResolver::CLASS, |_| {
        Ok(ValueResolverObject::value(BackedEnumValueResolver::new(
            program::current().enums,
        )))
    });
    add(registry, QueryParameterValueResolver::CLASS, |_| {
        Ok(ValueResolverObject::value(
            QueryParameterValueResolver::new(program::current().enums),
        ))
    });
    add(registry, RequestHeaderValueResolver::CLASS, |_| {
        Ok(ValueResolverObject::value(RequestHeaderValueResolver))
    });
    if registry.class(REQUEST_PAYLOAD_VALUE_RESOLVER).is_none() {
        // the class's methods, which a lazy proxy of the service forwards
        for (interface, method, is_static) in [
            (
                "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface",
                "resolve",
                false,
            ),
            (
                "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface",
                "getSubscribedEvents",
                true,
            ),
        ] {
            if registry.class(interface).is_none() {
                registry.add_class(
                    ClassMetadata::interface(interface)
                        .with_method(MethodMetadata::public(method).with_static(is_static)),
                );
            }
        }
        registry.add_class(
            ClassMetadata::class(REQUEST_PAYLOAD_VALUE_RESOLVER)
                .with_interfaces(&[
                    "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface",
                    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface",
                ])
                .with_method(MethodMetadata::public("resolve"))
                .with_method(MethodMetadata::public("onKernelControllerArguments"))
                .with_method(MethodMetadata::public("getSubscribedEvents").with_static(true)),
        );
    }
    add(registry, REQUEST_PAYLOAD_VALUE_RESOLVER, |_| {
        // the dispatcher's listener closure calls the method through
        // `PhpObject` (`[$service, 'onKernelControllerArguments']`)
        Ok(
            CallableObject::subscriber(Arc::new(UnportedRequestPayloadValueResolver))
                .with_methods(&["onKernelControllerArguments"], |_, _| {
                    Some(Ok(Value::Null))
                })
                .into_value(),
        )
    });
    add(registry, RateLimitValueResolver::CLASS, |_| {
        Ok(CallableObject::subscriber(Arc::new(RateLimitValueResolver::new())).into_value())
    });
    add(registry, DATE_TIME_VALUE_RESOLVER, |arguments| {
        let clock = ValueClock::of(&argument(arguments, 0, "clock"))
            .map(|clock| Arc::new(clock) as ResolverClock);
        Ok(ValueResolverObject::value(DateTimeValueResolver::new(
            clock,
        )))
    });
    add(registry, UID_VALUE_RESOLVER, |_| {
        Ok(ValueResolverObject::value(UidValueResolver::with_classes(
            symfony_dependency_injection::class_metadata::current_class_registry(),
        )))
    });
    add(registry, ServiceValueResolver::CLASS, |arguments| {
        let container = argument(arguments, 0, "container");
        let locator = arc_of::<ServiceLocator>(&container).ok_or_else(|| {
            type_error(
                ServiceValueResolver::CLASS,
                0,
                "container",
                "Psr\\Container\\ContainerInterface",
                &container,
            )
        })?;
        Ok(ValueResolverObject::value(ServiceValueResolver::new(
            locator,
        )))
    });

    add(registry, response_listener::CLASS, |arguments| {
        Ok(subscriber(ResponseListener::new(
            string(&argument(arguments, 0, "charset")),
            argument(arguments, 1, "addContentLanguageHeader").is_truthy(),
        )))
    });
    add(registry, locale_listener::CLASS, |arguments| {
        let router = argument(arguments, 2, "router");
        let router: Option<Arc<dyn RequestContextAwareInterface>> = if router.is_null() {
            None
        } else {
            Some(Arc::new(ContextAware(router)))
        };
        let enabled = argument(arguments, 4, "enabledLocales");
        let enabled = enabled.as_array().cloned().unwrap_or_default();
        Ok(subscriber(LocaleListener::new(
            request_stack(&argument(arguments, 0, "requestStack")),
            string(&argument(arguments, 1, "defaultLocale")),
            router,
            argument(arguments, 3, "useAcceptLanguageHeader").is_truthy(),
            &enabled,
        )))
    });
    add(registry, locale_aware_listener::CLASS, |arguments| {
        let services = argument(arguments, 0, "localeAwareServices");
        Ok(subscriber(LocaleAwareListener::with_iterable(
            move || iterable_entries(&services).map_err(throwable),
            request_stack(&argument(arguments, 1, "requestStack")),
        )))
    });
    add(registry, session_listener::CLASS, |arguments| {
        let listener = SessionListener::new(
            psr_container_of(&argument(arguments, 0, "container")),
            argument(arguments, 1, "debug").is_truthy(),
            argument(arguments, 2, "sessionOptions")
                .as_array()
                .cloned()
                .unwrap_or_default(),
        );
        let methods = listener.clone();
        Ok(CallableObject::subscriber(Arc::new(listener))
            .with_interfaces(&[RESET_INTERFACE])
            .with_methods(&["reset", "onSessionUsage"], move |name, _| {
                let result = if name.eq_ignore_ascii_case("reset") {
                    methods.reset()
                } else {
                    methods.on_session_usage()
                };
                Some(result.map(|()| Value::Null).map_err(|e| thrown(&e)))
            })
            .into_value())
    });
    add(registry, validate_request_listener::CLASS, |_| {
        Ok(subscriber(ValidateRequestListener))
    });
    add(registry, disallow_robots_indexing_listener::CLASS, |_| {
        Ok(subscriber(DisallowRobotsIndexingListener))
    });
    add(registry, error_listener::CLASS, |arguments| {
        Ok(subscriber(ErrorListener::new(
            argument(arguments, 0, "controller"),
            logger(&argument(arguments, 1, "logger")),
            argument(arguments, 2, "debug").is_truthy(),
            exceptions_mapping(&argument(arguments, 3, "exceptionsMapping")),
            loggers(&argument(arguments, 4, "loggers")),
        )))
    });
    add(registry, cache_attribute_listener::CLASS, |arguments| {
        let expression_language = argument(arguments, 0, "expressionLanguage");
        Ok(subscriber(
            ExpressionLanguageObject::created(&expression_language)?
                .map_or_else(CacheAttributeListener::new, |language| {
                    CacheAttributeListener::with_expression_language(language)
                }),
        ))
    });
    add(
        registry,
        is_signature_valid_attribute_listener::CLASS,
        |arguments| {
            let class = is_signature_valid_attribute_listener::CLASS;
            let signer = uri_signer_argument(arguments, class, 0, "uriSigner");
            Ok(subscriber(IsSignatureValidAttributeListener::new(
                Arc::new(signer),
            )))
        },
    );
    add(
        registry,
        controller_attributes_listener::CLASS,
        |arguments| {
            Ok(subscriber(
                ControllerAttributesListener::with_expression_language(
                    attributes_by_event(&argument(arguments, 0, "attributesWithListenersByEvent")),
                    ExpressionLanguageObject::created(&argument(
                        arguments,
                        1,
                        "expressionLanguage",
                    ))?,
                ),
            ))
        },
    );

    add(registry, error_controller::CLASS, |arguments| {
        let kernel_value = argument(arguments, 0, "kernel");
        let kernel = HttpKernelObject::from_value(&kernel_value).ok_or_else(|| {
            type_error(
                error_controller::CLASS,
                0,
                "kernel",
                "Symfony\\Component\\HttpKernel\\HttpKernelInterface",
                &kernel_value,
            )
        })?;
        let renderer_value = argument(arguments, 2, "errorRenderer");
        let renderer = ErrorRendererObject::of(&renderer_value).ok_or_else(|| {
            type_error(
                error_controller::CLASS,
                2,
                "errorRenderer",
                ERROR_RENDERER_INTERFACE,
                &renderer_value,
            )
        })?;
        Ok(Value::new_object(ErrorControllerObject(
            ErrorController::new(
                Arc::clone(kernel.http_kernel()),
                argument(arguments, 1, "controller"),
                renderer,
            ),
        )))
    });
    if registry.class(ERROR_RENDERER_INTERFACE).is_none() {
        // for `LazyClosure`'s adapter of the interface (`error_renderer.php`)
        registry.add_class(
            ClassMetadata::interface(ERROR_RENDERER_INTERFACE).with_method(
                MethodMetadata::public("render")
                    .with_return_type(symfony_error_handler::FlattenException::CLASS),
            ),
        );
    }
    add(registry, FILE_LINK_FORMATTER, file_link_formatter);
    add(registry, HTML_ERROR_RENDERER, html_error_renderer);
    // `new CliErrorRenderer()`.
    add(registry, CLI_ERROR_RENDERER, |_| {
        Ok(ErrorRendererObject::value(
            CLI_ERROR_RENDERER,
            Arc::new(symfony_error_handler::error_renderer::cli_error_renderer::CliErrorRenderer),
        ))
    });
    add_static(
        registry,
        HTML_ERROR_RENDERER,
        "isDebug",
        html_error_renderer_is_debug,
    );
    add_static(
        registry,
        HTML_ERROR_RENDERER,
        "getAndCleanOutputBuffer",
        html_error_renderer_output_buffer,
    );
}

/// `Symfony\Component\HttpKernel\DependencyInjection\LazyLoadingFragmentHandler`.
pub const LAZY_LOADING_FRAGMENT_HANDLER: &str =
    "Symfony\\Component\\HttpKernel\\DependencyInjection\\LazyLoadingFragmentHandler";
/// `Symfony\Component\HttpKernel\Fragment\InlineFragmentRenderer`.
pub const INLINE_FRAGMENT_RENDERER: &str =
    "Symfony\\Component\\HttpKernel\\Fragment\\InlineFragmentRenderer";

/// `Symfony\Component\HttpFoundation\UriSigner`.
pub const URI_SIGNER: &str = "Symfony\\Component\\HttpFoundation\\UriSigner";

/// A `uri_signer` service as a PHP value.
#[derive(Debug, Clone)]
pub struct UriSignerObject(pub Arc<UriSigner>);

impl UriSignerObject {
    /// The signer as a value.
    pub fn value(signer: Arc<UriSigner>) -> Value {
        Value::new_object(Self(signer))
    }

    /// The signer a value holds.
    #[must_use]
    pub fn of(value: &Value) -> Option<Arc<UriSigner>> {
        Some(Arc::clone(&value.as_object()?.downcast_ref::<Self>()?.0))
    }
}

impl PhpObject for UriSignerObject {
    fn class(&self) -> &str {
        URI_SIGNER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The `UriSigner` argument `i` (`$name`) of `class`'s constructor: a
/// lazy service (`uri_signer` is lazy) gives its signer at its first use.
fn uri_signer_argument(
    arguments: &PhpArray,
    class: &'static str,
    i: i64,
    name: &'static str,
) -> crate::fragment::LazyUriSigner {
    let value = argument(arguments, i, name);
    crate::fragment::LazyUriSigner::new(move || {
        let value = initialize_lazy_object(&value).map_err(throwable)?;
        UriSignerObject::of(&value)
            .ok_or_else(|| throwable(type_error(class, i, name, URI_SIGNER, &value)))
    })
}

/// The constructors of `uri_signer`, `fragment.uri_generator` and
/// `fragment.listener`.
fn register_uri_signer_classes(registry: &mut ClassRegistry) {
    add(registry, URI_SIGNER, |arguments| {
        let hash = argument(arguments, 1, "hashParameter");
        let expiration = argument(arguments, 2, "expirationParameter");
        let text = |value: &Value| string(value).to_string_lossy().into_owned();
        let hash = (!hash.is_null()).then(|| text(&hash));
        let expiration = (!expiration.is_null()).then(|| text(&expiration));
        let clock = ValueClock::of(&argument(arguments, 3, "clock"))
            .map(|clock| Arc::new(clock) as ResolverClock);
        let secrets: Secrets = match argument(arguments, 0, "secret") {
            Value::Array(secrets) => secrets
                .values()
                .map(|secret| string(secret).as_bytes().to_vec())
                .collect::<Vec<Vec<u8>>>()
                .into(),
            secret => string(&secret).as_bytes().into(),
        };
        let default_expiration = argument(arguments, 4, "defaultExpiration");
        let default_expiration = match &default_expiration {
            Value::Null => None,
            Value::Object(object) => object
                .downcast_ref::<DateInterval>()
                .map(|interval| DefaultExpiration::Interval(*interval)),
            seconds => Some(DefaultExpiration::Seconds(
                php2rs_compatibility_tools::value::ops::to_int(seconds),
            )),
        };
        let signer = UriSigner::new(secrets, hash.as_deref(), expiration.as_deref(), clock)
            .map_err(|e| {
                Error::new(
                    ErrorKind::Other(e.class().name().to_owned()),
                    e.message().to_string_lossy().into_owned(),
                )
            })?;
        Ok(UriSignerObject::value(Arc::new(
            signer.with_default_expiration(default_expiration),
        )))
    });
    add(
        registry,
        crate::fragment::fragment_uri_generator::FRAGMENT_URI_GENERATOR,
        |arguments| {
            let class = crate::fragment::fragment_uri_generator::FRAGMENT_URI_GENERATOR;
            let signer = (!argument(arguments, 1, "signer").is_null())
                .then(|| uri_signer_argument(arguments, class, 1, "signer"));
            let stack = argument(arguments, 2, "requestStack");
            let stack = (!stack.is_null()).then(|| request_stack(&stack));
            let generator = crate::fragment::FragmentUriGenerator::with_lazy_signer(
                string(&argument(arguments, 0, "fragmentPath")),
                signer,
                stack,
            );
            Ok(crate::fragment::FragmentUriGeneratorObject::value(
                Arc::new(
                    match expiration_argument(&argument(arguments, 3, "expiration")) {
                        Some(expiration) => generator.with_expiration(expiration),
                        None => generator,
                    },
                ),
            ))
        },
    );
    add(registry, crate::fragment_listener::CLASS, |arguments| {
        let signer = uri_signer_argument(arguments, crate::fragment_listener::CLASS, 0, "signer");
        let path = argument(arguments, 1, "fragmentPath");
        let path = (!path.is_null()).then(|| string(&path).to_string_lossy().into_owned());
        Ok(subscriber(
            crate::fragment_listener::FragmentListener::with_lazy_signer(signer, path.as_deref()),
        ))
    });
}

/// The `$expiration` of a signed URI (`\DateTimeInterface|\DateInterval|
/// int`); `None` for the default.
fn expiration_argument(value: &Value) -> Option<Expiration> {
    match value {
        Value::Null => None,
        Value::Object(object) => object
            .downcast_ref::<DateInterval>()
            .map(|interval| Expiration::Interval(*interval))
            .or_else(|| {
                object
                    .downcast_ref::<DateTimeImmutable>()
                    .map(|date| Expiration::Date(date.clone()))
            }),
        value => Some(Expiration::Timestamp(
            php2rs_compatibility_tools::value::ops::to_int(value),
        )),
    }
}

/// The constructors of the fragment services: `fragment.handler`
/// (`LazyLoadingFragmentHandler` over the renderer locator) and
/// `fragment.renderer.inline`.
fn register_fragment_classes(registry: &mut ClassRegistry) {
    add(registry, LAZY_LOADING_FRAGMENT_HANDLER, |arguments| {
        let container_value = argument(arguments, 0, "container");
        let container = arc_of::<ServiceLocator>(&container_value).ok_or_else(|| {
            type_error(
                LAZY_LOADING_FRAGMENT_HANDLER,
                0,
                "container",
                "Psr\\Container\\ContainerInterface",
                &container_value,
            )
        })?;
        let handler = crate::fragment::FragmentHandler::lazy_loading(
            container,
            request_stack(&argument(arguments, 1, "requestStack")),
            argument(arguments, 2, "debug").is_truthy(),
        );
        Ok(crate::fragment::FragmentHandlerObject::value(
            LAZY_LOADING_FRAGMENT_HANDLER,
            Arc::new(handler),
        ))
    });
    add(registry, INLINE_FRAGMENT_RENDERER, |arguments| {
        let kernel_value = argument(arguments, 0, "kernel");
        let kernel = HttpKernelObject::from_value(&kernel_value).ok_or_else(|| {
            type_error(
                INLINE_FRAGMENT_RENDERER,
                0,
                "kernel",
                "Symfony\\Component\\HttpKernel\\HttpKernelInterface",
                &kernel_value,
            )
        })?;
        let dispatcher = dispatcher_of(&argument(arguments, 1, "dispatcher"));
        Ok(crate::fragment::FragmentRendererObject::value(Arc::new(
            crate::fragment::InlineFragmentRenderer::new(
                Arc::clone(kernel.http_kernel()),
                dispatcher,
            )
            .with_logger(logger(&argument(arguments, 2, "logger"))),
        )))
    });
}

/// The stopwatch argument of a traceable resolver.
fn stopwatch_argument(
    class: &str,
    arguments: &PhpArray,
) -> Result<Arc<symfony_stopwatch::Stopwatch>> {
    let value = argument(arguments, 1, "stopwatch");
    crate::debug::services::StopwatchObject::of(&value).ok_or_else(|| {
        type_error(
            class,
            1,
            "stopwatch",
            "Symfony\\Component\\Stopwatch\\Stopwatch",
            &value,
        )
    })
}

/// Declares the constructors of `TraceableControllerResolver`
/// (`debug.controller_resolver`) and `TraceableArgumentResolver`
/// (`debug.argument_resolver`).
fn register_traceable_resolvers(registry: &mut ClassRegistry) {
    add(registry, TRACEABLE_CONTROLLER_RESOLVER, |arguments| {
        let value = initialize_lazy_object(&argument(arguments, 0, "resolver"))?;
        let resolver = arc_of::<ControllerResolverObject>(&value).ok_or_else(|| {
            type_error(
                TRACEABLE_CONTROLLER_RESOLVER,
                0,
                "resolver",
                "Symfony\\Component\\HttpKernel\\Controller\\ControllerResolverInterface",
                &value,
            )
        })?;
        let stopwatch = stopwatch_argument(TRACEABLE_CONTROLLER_RESOLVER, arguments)?;
        Ok(resolver.traceable(stopwatch))
    });
    add(registry, TRACEABLE_ARGUMENT_RESOLVER, |arguments| {
        let value = initialize_lazy_object(&argument(arguments, 0, "resolver"))?;
        let resolver = value
            .as_object()
            .and_then(|o| o.downcast_ref::<ArgumentResolverObject>())
            .map(|object| Arc::clone(&object.0))
            .ok_or_else(|| {
                type_error(
                    TRACEABLE_ARGUMENT_RESOLVER,
                    0,
                    "resolver",
                    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolverInterface",
                    &value,
                )
            })?;
        let stopwatch = stopwatch_argument(TRACEABLE_ARGUMENT_RESOLVER, arguments)?;
        Ok(Value::new_object(ArgumentResolverObject(Arc::new(
            crate::traceable_argument_resolver::TraceableArgumentResolver::new(resolver, stopwatch),
        ))))
    });
    add(
        registry,
        crate::traceable_value_resolver::TraceableValueResolver::CLASS,
        |arguments| {
            let class = crate::traceable_value_resolver::TraceableValueResolver::CLASS;
            let value = initialize_lazy_object(&argument(arguments, 0, "inner"))?;
            let inner = ValueResolverObject::of(&value).ok_or_else(|| {
                type_error(
                    class,
                    0,
                    "inner",
                    "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface",
                    &value,
                )
            })?;
            let stopwatch = stopwatch_argument(class, arguments)?;
            Ok(ValueResolverObject::value(
                crate::traceable_value_resolver::TraceableValueResolver::new(inner, stopwatch),
            ))
        },
    );
    add_static(
        registry,
        crate::traceable_value_resolver::SOURCE_CLASS,
        "wrap",
        |arguments| {
            let class = crate::traceable_value_resolver::SOURCE_CLASS;
            let value = initialize_lazy_object(&argument(arguments, 0, "inner"))?;
            let inner = ValueResolverObject::of(&value).ok_or_else(|| {
                type_error(
                    class,
                    0,
                    "inner",
                    "Symfony\\Component\\HttpKernel\\Controller\\ValueResolverInterface",
                    &value,
                )
            })?;
            let stopwatch = stopwatch_argument(class, arguments)?;
            Ok(ValueResolverObject::value(
                crate::traceable_value_resolver::TraceableValueResolver::new(inner, stopwatch),
            ))
        },
    );
}
