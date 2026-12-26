//! The run-time services of `FrameworkBundle`'s `messenger.php` and
//! `messenger_debug.php` for a container's class registry: the buses
//! (`MessageBus`, `TraceableMessageBus`), the middleware, the handlers and
//! senders locators, the handler descriptors and (feature
//! `data-collector`) the `data_collector.messenger` collector.
//!
//! A bus service is a [`MessageBusObject`], a middleware service a
//! [`MiddlewareObject`]: its `setLogger()` call is kept until the bus
//! first asks for the middleware. A handler service that is not a
//! closure is a [`HandlerObject`] (what a component gives for its
//! handler class) or an object with `__invoke()`.
//!
//! The bus reads its middleware from the container's `IteratorArgument`
//! at each dispatch, as PHP's `MessageBus` does with an
//! `\IteratorAggregate`; the handlers locator reads its handler
//! descriptors at the first message: the container cannot give an
//! iterator's services while it makes the service that holds it.
//!
//! `HandleMessageMiddleware`'s `clock` argument (the `clock` service, a
//! `Clock` over the global clock) is the global clock.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use psr_log::LoggerInterface;
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::dispatcher_of;

use crate::container::ContainerInterface;
use crate::exception::{ExceptionClass, MessengerException, Throwable};
use crate::handler::handler_descriptor::{HandlerDescriptor, HandlerFn};
use crate::handler::handlers_locator::{HandlersLocator, HandlersLocatorInterface};
use crate::middleware::{
    AddBusNameStampMiddleware, AddDefaultStampsMiddleware, DecodeFailedMessageMiddleware,
    DispatchAfterCurrentBusMiddleware, FailedMessageProcessingMiddleware, HandleMessageMiddleware,
    Middleware, MiddlewareInterface, RejectRedeliveredMessageMiddleware, SendMessageMiddleware,
    StackInterface,
};
use crate::transport::sender::{SenderInterface, SendersLocator, SendersLocatorInterface};
use crate::transport::serialization::SerializerInterface;
use crate::{Envelope, MessageBus, MessageBusInterface, TraceableMessageBus};

mod stamps;
mod transport;

pub use transport::{
    IN_MEMORY_TRANSPORT_FACTORY, ROUTABLE_MESSAGE_BUS, SERIALIZER, SYNC_TRANSPORT_FACTORY,
    TRANSPORT_FACTORY, TRANSPORT_FACTORY_INTERFACE, TRANSPORT_INTERFACE, TransportFactoryObject,
    TransportObject, receiver_of, transport_factory_of, transport_of,
};

/// `MessageBusInterface::class`.
pub const MESSAGE_BUS_INTERFACE: &str = "Symfony\\Component\\Messenger\\MessageBusInterface";
/// `MessageBus::class`.
pub const MESSAGE_BUS: &str = "Symfony\\Component\\Messenger\\MessageBus";
/// `MiddlewareInterface::class`.
pub const MIDDLEWARE_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\MiddlewareInterface";
/// `HandlersLocator::class`.
pub const HANDLERS_LOCATOR: &str = "Symfony\\Component\\Messenger\\Handler\\HandlersLocator";
/// `SendersLocator::class`.
pub const SENDERS_LOCATOR: &str =
    "Symfony\\Component\\Messenger\\Transport\\Sender\\SendersLocator";
/// `AddDefaultStampsMiddleware::class`.
const ADD_DEFAULT_STAMPS: &str =
    "Symfony\\Component\\Messenger\\Middleware\\AddDefaultStampsMiddleware";
/// `AddBusNameStampMiddleware::class`.
const ADD_BUS_NAME_STAMP: &str =
    "Symfony\\Component\\Messenger\\Middleware\\AddBusNameStampMiddleware";
/// `DispatchAfterCurrentBusMiddleware::class`.
const DISPATCH_AFTER_CURRENT_BUS: &str =
    "Symfony\\Component\\Messenger\\Middleware\\DispatchAfterCurrentBusMiddleware";
/// `FailedMessageProcessingMiddleware::class`.
const FAILED_MESSAGE_PROCESSING: &str =
    "Symfony\\Component\\Messenger\\Middleware\\FailedMessageProcessingMiddleware";
/// `SendMessageMiddleware::class`.
const SEND_MESSAGE: &str = "Symfony\\Component\\Messenger\\Middleware\\SendMessageMiddleware";
/// `HandleMessageMiddleware::class`.
const HANDLE_MESSAGE: &str = "Symfony\\Component\\Messenger\\Middleware\\HandleMessageMiddleware";
/// `Symfony\Component\Clock\ClockInterface`.
const CLOCK_INTERFACE: &str = "Symfony\\Component\\Clock\\ClockInterface";

/// A shared logger.
type Logger = Arc<dyn LoggerInterface + Send + Sync>;

/// The logger of a `logger` service value.
struct ServiceLogger(Arc<dyn LoggerInterface>);

impl LoggerInterface for ServiceLogger {
    fn log(&self, level: psr_log::LogLevel, message: &str, context: psr_log::Context) {
        self.0.log(level, message, context);
    }
}

/// The value at `index` (or `name`) of a constructor's arguments, `null`
/// when it is not given.
fn argument(arguments: &PhpArray, index: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(index))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

/// PHP's `TypeError` for the argument `position` (from 1) of `method`.
fn type_error(method: &str, position: i64, name: &str, expected: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given.debug_type()
        ),
    )
}

/// A message bus service.
pub struct MessageBusObject {
    class: &'static str,
    bus: Arc<dyn MessageBusInterface>,
    traceable: Option<Arc<TraceableMessageBus>>,
}

impl fmt::Debug for MessageBusObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MessageBusObject")
            .field(&self.class)
            .finish()
    }
}

impl MessageBusObject {
    /// The bus `bus` of the class `class`, as a PHP value.
    pub fn value(class: &'static str, bus: Arc<dyn MessageBusInterface>) -> Value {
        Value::new_object(Self {
            class,
            bus,
            traceable: None,
        })
    }

    /// A `TraceableMessageBus`, as a PHP value.
    pub fn traceable(bus: Arc<TraceableMessageBus>) -> Value {
        Value::new_object(Self {
            class: TraceableMessageBus::CLASS,
            bus: Arc::clone(&bus) as Arc<dyn MessageBusInterface>,
            traceable: Some(bus),
        })
    }
}

impl PhpObject for MessageBusObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class) || class.eq_ignore_ascii_case(MESSAGE_BUS_INTERFACE)
    }
}

/// The bus a PHP value holds, if it is a bus service.
pub fn bus_of(value: &Value) -> Option<Arc<dyn MessageBusInterface>> {
    let object = value.as_object()?.downcast_ref::<MessageBusObject>()?;
    Some(Arc::clone(&object.bus))
}

/// The `TraceableMessageBus` a PHP value holds, if it is one.
pub fn traceable_bus_of(value: &Value) -> Option<Arc<TraceableMessageBus>> {
    let object = value.as_object()?.downcast_ref::<MessageBusObject>()?;
    object.traceable.clone()
}

/// What makes a middleware once its logger is known.
type Build = Box<dyn FnOnce(Option<Logger>) -> Middleware + Send>;

/// A middleware service before and after the bus first asks for it.
enum MiddlewareState {
    Pending(Option<Build>, Option<Logger>),
    Built(Middleware),
}

/// A middleware service: `setLogger()` (for a `LoggerAwareInterface`
/// middleware) is kept until the middleware is made.
pub struct MiddlewareObject {
    class: &'static str,
    logger_aware: bool,
    state: Mutex<MiddlewareState>,
}

impl fmt::Debug for MiddlewareObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MiddlewareObject")
            .field(&self.class)
            .finish()
    }
}

impl MiddlewareObject {
    /// The middleware `middleware` of the class `class`, as a PHP value.
    pub fn value(class: &'static str, middleware: Middleware) -> Value {
        Value::new_object(Self {
            class,
            logger_aware: false,
            state: Mutex::new(MiddlewareState::Built(middleware)),
        })
    }

    /// A `LoggerAwareInterface` middleware that `build` makes with the
    /// logger `setLogger()` gave.
    pub fn logger_aware(
        class: &'static str,
        build: impl FnOnce(Option<Logger>) -> Middleware + Send + 'static,
    ) -> Value {
        Value::new_object(Self {
            class,
            logger_aware: true,
            state: Mutex::new(MiddlewareState::Pending(Some(Box::new(build)), None)),
        })
    }

    /// The middleware, made at the first call.
    fn middleware(&self) -> Middleware {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let MiddlewareState::Pending(build, logger) = &mut *state {
            let middleware = build.take().map_or_else(
                || Arc::new(FailedMessageProcessingMiddleware::new(None)) as Middleware,
                |build| build(logger.take()),
            );
            *state = MiddlewareState::Built(middleware);
        }
        match &*state {
            MiddlewareState::Built(middleware) => Arc::clone(middleware),
            MiddlewareState::Pending(..) => unreachable!("built above"),
        }
    }
}

impl PhpObject for MiddlewareObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || class.eq_ignore_ascii_case(MIDDLEWARE_INTERFACE)
            || (self.logger_aware && class.eq_ignore_ascii_case("Psr\\Log\\LoggerAwareInterface"))
    }

    fn methods(&self) -> Vec<String> {
        if self.logger_aware {
            vec!["setLogger".to_owned()]
        } else {
            Vec::new()
        }
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !self.logger_aware || !name.eq_ignore_ascii_case("setLogger") {
            return None;
        }
        let given = arguments.first().cloned().unwrap_or_default();
        let Some(logger) = logger_of(&given) else {
            return Some(Err(Thrown::new(
                "TypeError",
                format!(
                    "{}::setLogger(): Argument #1 ($logger) must be of type Psr\\Log\\LoggerInterface, {} given",
                    self.class,
                    given.debug_type()
                ),
                0,
            )));
        };
        let logger: Logger = Arc::new(ServiceLogger(logger));
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let MiddlewareState::Pending(_, slot) = &mut *state {
            *slot = Some(logger);
        }
        Some(Ok(Value::Null))
    }
}

/// The middleware a PHP value holds, if it is a middleware service.
pub fn middleware_of(value: &Value) -> Option<Middleware> {
    let object = value.as_object()?.downcast_ref::<MiddlewareObject>()?;
    Some(object.middleware())
}

/// A value of the bus's middleware iterator that is no middleware: PHP's
/// `TypeError` when the bus calls its `handle()`.
struct NotAMiddleware(String);

impl MiddlewareInterface for NotAMiddleware {
    fn handle(
        &self,
        _envelope: Envelope,
        _stack: &dyn StackInterface,
    ) -> crate::exception::Result<Envelope> {
        Err(MessengerException::new(
            ExceptionClass::Logic,
            format!("Call to undefined method {}::handle()", self.0),
        )
        .into())
    }
}

/// A middleware service that the container cannot create: the bus throws
/// the container's exception when it reaches this middleware.
struct NotCreated(Throwable);

impl MiddlewareInterface for NotCreated {
    fn handle(
        &self,
        _envelope: Envelope,
        _stack: &dyn StackInterface,
    ) -> crate::exception::Result<Envelope> {
        Err(Arc::clone(&self.0))
    }
}

/// The middleware of a container value: a middleware service, or one
/// that throws PHP's error for another value.
fn middleware_or_error(value: &Value) -> Middleware {
    middleware_of(value).unwrap_or_else(|| Arc::new(NotAMiddleware(value.debug_type())))
}

/// The values of an iterable argument: an array's, or a
/// `RewindableGenerator`'s.
fn iterable_values(value: &Value) -> Vec<Value> {
    if let Some(generator) =
        symfony_dependency_injection::object::downcast::<RewindableGenerator>(value)
    {
        return generator
            .get_iterator()
            .filter_map(std::result::Result::ok)
            .map(|(_, value)| value)
            .collect();
    }
    value
        .as_array()
        .map_or_default(|array| array.values().cloned().collect())
}

/// `new MessageBus($middlewareHandlers)`.
fn new_message_bus(arguments: &PhpArray) -> Result<Value> {
    let handlers = argument(arguments, 0, "middlewareHandlers");
    let bus = if symfony_dependency_injection::object::downcast::<RewindableGenerator>(&handlers)
        .is_some()
    {
        MessageBus::aggregate(Arc::new(move || {
            symfony_dependency_injection::object::downcast::<RewindableGenerator>(&handlers)
                .map_or_default(|generator| {
                    generator
                        .get_iterator()
                        .map(|item| match item {
                            Ok((_, value)) => middleware_or_error(&value),
                            Err(e) => Arc::new(NotCreated(Arc::new(
                                symfony_dependency_injection::exception::to_thrown(e),
                            ))),
                        })
                        .collect()
                })
        }))
    } else if handlers.is_null() {
        MessageBus::new(Vec::new())
    } else if let Some(array) = handlers.as_array() {
        MessageBus::new(array.values().map(middleware_or_error).collect())
    } else {
        return Err(type_error(
            &format!("{MESSAGE_BUS}::__construct"),
            1,
            "middlewareHandlers",
            "iterable",
            &handlers,
        ));
    };
    Ok(MessageBusObject::value(MESSAGE_BUS, Arc::new(bus)))
}

/// `new TraceableMessageBus($decoratedBus, $disabled)`.
fn new_traceable_message_bus(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{}::__construct", TraceableMessageBus::CLASS);
    let decorated = argument(arguments, 0, "decoratedBus");
    let bus = bus_of(&decorated).ok_or_else(|| {
        type_error(
            &method,
            1,
            "decoratedBus",
            MESSAGE_BUS_INTERFACE,
            &decorated,
        )
    })?;
    let disabled_value = argument(arguments, 1, "disabled");
    let disabled: Option<crate::traceable_message_bus::Disabled> = if disabled_value.is_null() {
        None
    } else {
        if Closure::from_value(&disabled_value).is_none() {
            return Err(type_error(
                &method,
                2,
                "disabled",
                "?Closure",
                &disabled_value,
            ));
        }
        Some(Arc::new(move || {
            Closure::from_value(&disabled_value)
                .and_then(|c| c.invoke(&[]).ok())
                .is_some_and(|v| v.is_truthy())
        }))
    };
    Ok(MessageBusObject::traceable(Arc::new(
        TraceableMessageBus::new(bus, disabled),
    )))
}

/// A middleware without arguments.
fn simple_middleware(class: &'static str, middleware: Middleware) -> Value {
    MiddlewareObject::value(class, middleware)
}

/// `new AddBusNameStampMiddleware($busName)`.
fn new_add_bus_name_stamp(arguments: &PhpArray) -> Value {
    let name = argument(arguments, 0, "busName")
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned());
    simple_middleware(
        ADD_BUS_NAME_STAMP,
        Arc::new(AddBusNameStampMiddleware::new(name)),
    )
}

/// A container service locator as a messenger container of `T`.
struct LocatorContainer<T: ?Sized> {
    locator: Value,
    convert: fn(&Value) -> Option<Arc<T>>,
}

impl<T: ?Sized + Send + Sync> ContainerInterface<T> for LocatorContainer<T> {
    fn has(&self, id: &str) -> bool {
        symfony_dependency_injection::object::downcast::<ServiceLocator>(&self.locator)
            .is_some_and(|locator| locator.has(id))
    }

    fn get(&self, id: &str) -> Option<Arc<T>> {
        let locator =
            symfony_dependency_injection::object::downcast::<ServiceLocator>(&self.locator)?;
        (self.convert)(&locator.get(id).ok()?)
    }
}

/// A sender service.
pub struct SenderObject {
    class: String,
    sender: Arc<dyn SenderInterface>,
}

impl fmt::Debug for SenderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SenderObject").field(&self.class).finish()
    }
}

impl SenderObject {
    /// The sender `sender` of the class `class`, as a PHP value.
    pub fn value(class: impl Into<String>, sender: Arc<dyn SenderInterface>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            sender,
        })
    }
}

impl PhpObject for SenderObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The sender a PHP value holds, if it is a sender service.
fn sender_of(value: &Value) -> Option<Arc<dyn SenderInterface>> {
    let Some(object) = value.as_object()?.downcast_ref::<SenderObject>() else {
        return transport::transport_sender_of(value);
    };
    Some(Arc::clone(&object.sender))
}

/// A transport serializer service.
pub struct SerializerObject {
    class: String,
    serializer: Arc<dyn SerializerInterface>,
}

impl fmt::Debug for SerializerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SerializerObject")
            .field(&self.class)
            .finish()
    }
}

impl SerializerObject {
    /// The serializer `serializer` of the class `class`, as a PHP value.
    pub fn value(class: impl Into<String>, serializer: Arc<dyn SerializerInterface>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            serializer,
        })
    }
}

impl PhpObject for SerializerObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The serializer a PHP value holds, if it is a serializer service.
pub fn serializer_of(value: &Value) -> Option<Arc<dyn SerializerInterface>> {
    let object = value.as_object()?.downcast_ref::<SerializerObject>()?;
    Some(Arc::clone(&object.serializer))
}

/// The items of an array as strings.
fn strings(values: &PhpArray) -> Vec<String> {
    values
        .values()
        .filter_map(Value::to_php_string)
        .map(|value| value.to_string_lossy().into_owned())
        .collect()
}

/// A `?array` argument with strings.
fn optional_strings(arguments: &PhpArray, index: i64, name: &str) -> Option<Vec<String>> {
    match argument(arguments, index, name) {
        Value::Array(values) => Some(strings(&values)),
        _ => None,
    }
}

/// `new SigningSerializer($inner, $signingKey, $algorithm,
/// $acceptUnverified)`, or with a list of message types for `$algorithm`
/// (deprecated).
fn new_signing_serializer(arguments: &PhpArray) -> Result<Value> {
    use crate::transport::serialization::{SigningKeys, SigningSerializer};

    let error = |position: i64, name: &str, expected: &str, given: &Value| {
        let method = format!("{}::__construct", SigningSerializer::CLASS);
        type_error(&method, position, name, expected, given)
    };
    let inner_value = argument(arguments, 0, "inner");
    let inner = serializer_of(&inner_value).ok_or_else(|| {
        let interface =
            "Symfony\\Component\\Messenger\\Transport\\Serialization\\SerializerInterface";
        error(1, "inner", interface, &inner_value)
    })?;
    let keys = match argument(arguments, 1, "signingKey") {
        Value::String(key) => SigningKeys::from(key),
        Value::Object(key) if key.instance_of("Stringable") => SigningKeys::from(key),
        Value::Array(keys) => SigningKeys::from(&keys),
        other => return Err(error(2, "signingKey", "Stringable|array|string", &other)),
    };
    let accept_unverified = argument(arguments, 3, "acceptUnverified");
    let text = |value: &Value| match value {
        Value::String(text) => Some(text.to_string_lossy().into_owned()),
        _ => None,
    };
    let serializer = match argument(arguments, 2, "algorithm") {
        Value::Array(types) => SigningSerializer::with_signed_message_types(
            inner,
            keys,
            strings(&types),
            text(&accept_unverified).as_deref(),
        ),
        _ if matches!(accept_unverified, Value::String(_)) => {
            return Err(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                format!(
                    "Argument 4 passed to \"{}::__construct()\" must be of type bool, string given.",
                    SigningSerializer::CLASS
                ),
            ));
        }
        algorithm => SigningSerializer::new(
            inner,
            keys,
            text(&algorithm).as_deref(),
            accept_unverified.is_truthy(),
        ),
    }
    .map_err(|e| Error::new(ErrorKind::Other(e.class()), e.message().to_string_lossy()))?;
    Ok(SerializerObject::value(
        SigningSerializer::CLASS,
        Arc::new(serializer),
    ))
}

/// `new DeduplicateMiddleware($lockFactory)` (feature `lock`).
#[cfg(feature = "lock")]
fn new_deduplicate(arguments: &PhpArray) -> Result<Value> {
    use crate::middleware::DeduplicateMiddleware;

    let factory = argument(arguments, 0, "lockFactory");
    let Some(factory) = symfony_lock::dependency_injection::lock_factory_of(&factory) else {
        return Err(type_error(
            "Symfony\\Component\\Messenger\\Middleware\\DeduplicateMiddleware::__construct",
            1,
            "lockFactory",
            symfony_lock::dependency_injection::LOCK_FACTORY,
            &factory,
        ));
    };
    Ok(simple_middleware(
        DeduplicateMiddleware::CLASS,
        Arc::new(DeduplicateMiddleware::new(factory)),
    ))
}

/// `new RunCommandMessage($input, $throwOnFailure, $catchExceptions)`
/// (feature `console`).
#[cfg(feature = "console")]
fn new_run_command_message(arguments: &PhpArray) -> Result<Value> {
    use crate::run_command::RunCommandMessage;

    const METHOD: &str = "Symfony\\Component\\Console\\Messenger\\RunCommandMessage::__construct";
    let input = match argument(arguments, 0, "input") {
        Value::String(input) => input.to_string_lossy().into_owned(),
        other => return Err(type_error(METHOD, 1, "input", "string", &other)),
    };
    let flag = |position: i64, name: &str, default: bool| match argument(arguments, position, name)
    {
        Value::Null => Ok(default),
        Value::Bool(flag) => Ok(flag),
        other => Err(type_error(METHOD, position + 1, name, "bool", &other)),
    };
    let throw_on_failure = flag(1, "throwOnFailure", true)?;
    let catch_exceptions = flag(2, "catchExceptions", false)?;
    Ok(Value::from(RunCommandMessage::new(
        &input,
        throw_on_failure,
        catch_exceptions,
    )))
}

/// `new DecodeFailedMessageMiddleware($serializerLocator)`.
fn new_decode_failed_message(arguments: &PhpArray) -> Value {
    let locator = argument(arguments, 0, "serializerLocator");
    let container: Arc<dyn ContainerInterface<dyn SerializerInterface>> =
        Arc::new(LocatorContainer {
            locator,
            convert: serializer_of,
        });
    let middleware = DecodeFailedMessageMiddleware::new(container)
        .with_failure_transport_names(optional_strings(arguments, 1, "failureTransportNames"));
    simple_middleware(DecodeFailedMessageMiddleware::CLASS, Arc::new(middleware))
}

/// A senders locator service.
#[derive(Clone)]
struct SendersLocatorObject(Arc<dyn SendersLocatorInterface>);

impl fmt::Debug for SendersLocatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SendersLocatorObject")
    }
}

impl PhpObject for SendersLocatorObject {
    fn class(&self) -> &str {
        SENDERS_LOCATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(SENDERS_LOCATOR)
            || class.eq_ignore_ascii_case(
                "Symfony\\Component\\Messenger\\Transport\\Sender\\SendersLocatorInterface",
            )
    }
}

/// `new SendersLocator($sendersMap, $sendersLocator)`.
fn new_senders_locator(arguments: &PhpArray) -> Value {
    let map = argument(arguments, 0, "sendersMap");
    let senders_map = map.as_array().map_or_default(|array| {
        array
            .iter()
            .map(|(key, aliases)| {
                let aliases = aliases.as_array().map_or_default(|list| {
                    list.values()
                        .filter_map(Value::to_php_string)
                        .map(|s| s.to_string_lossy().into_owned())
                        .collect()
                });
                (String::from_utf8_lossy(&key.bytes()).into_owned(), aliases)
            })
            .collect()
    });
    let locator = argument(arguments, 1, "sendersLocator");
    let container: Arc<dyn ContainerInterface<dyn SenderInterface>> = Arc::new(LocatorContainer {
        locator,
        convert: sender_of,
    });
    Value::new_object(SendersLocatorObject(Arc::new(SendersLocator::new(
        senders_map,
        container,
    ))))
}

/// `new SendMessageMiddleware($sendersLocator, $eventDispatcher,
/// $allowNoSenders)`.
fn new_send_message(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{SEND_MESSAGE}::__construct");
    let locator_value = argument(arguments, 0, "sendersLocator");
    let locator = locator_value
        .as_object()
        .and_then(|object| object.downcast_ref::<SendersLocatorObject>())
        .map(|object| Arc::clone(&object.0))
        .ok_or_else(|| {
            type_error(
                &method,
                1,
                "sendersLocator",
                "Symfony\\Component\\Messenger\\Transport\\Sender\\SendersLocatorInterface",
                &locator_value,
            )
        })?;
    let dispatcher = dispatcher_of(&argument(arguments, 1, "eventDispatcher"));
    let allow_no_senders_value = argument(arguments, 2, "allowNoSenders");
    let allow_no_senders = allow_no_senders_value.is_null() || allow_no_senders_value.is_truthy();
    Ok(MiddlewareObject::logger_aware(
        SEND_MESSAGE,
        move |logger| {
            let mut middleware = SendMessageMiddleware::new(locator, dispatcher, allow_no_senders);
            if let Some(logger) = logger {
                middleware.set_logger(logger);
            }
            Arc::new(middleware)
        },
    ))
}

/// The handlers of a `HandlersLocator` service, read at the first
/// message (`$handlers[$type]` are the container's iterators).
struct LazyHandlersLocator {
    handlers: Vec<(String, Value)>,
    locator: OnceLock<HandlersLocator>,
}

impl HandlersLocatorInterface for LazyHandlersLocator {
    fn get_handlers(&self, envelope: &Envelope) -> Vec<HandlerDescriptor> {
        self.locator
            .get_or_init(|| {
                HandlersLocator::new(
                    self.handlers
                        .iter()
                        .map(|(r#type, descriptors)| {
                            (
                                r#type.clone(),
                                iterable_values(descriptors)
                                    .iter()
                                    .filter_map(handler_descriptor_of)
                                    .collect(),
                            )
                        })
                        .collect(),
                )
            })
            .get_handlers(envelope)
    }
}

/// A handlers locator service.
#[derive(Clone)]
struct HandlersLocatorObject(Arc<dyn HandlersLocatorInterface>);

impl fmt::Debug for HandlersLocatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HandlersLocatorObject")
    }
}

impl PhpObject for HandlersLocatorObject {
    fn class(&self) -> &str {
        HANDLERS_LOCATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(HANDLERS_LOCATOR)
            || class.eq_ignore_ascii_case(
                "Symfony\\Component\\Messenger\\Handler\\HandlersLocatorInterface",
            )
    }
}

/// `new HandlersLocator($handlers)`.
fn new_handlers_locator(arguments: &PhpArray) -> Value {
    let handlers = argument(arguments, 0, "handlers");
    let handlers = handlers.as_array().map_or_default(|array| {
        array
            .iter()
            .map(|(key, descriptors)| {
                (
                    String::from_utf8_lossy(&key.bytes()).into_owned(),
                    descriptors.clone(),
                )
            })
            .collect()
    });
    Value::new_object(HandlersLocatorObject(Arc::new(LazyHandlersLocator {
        handlers,
        locator: OnceLock::new(),
    })))
}

/// `new HandleMessageMiddleware($handlersLocator, $allowNoHandlers,
/// $clock)`.
fn new_handle_message(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{HANDLE_MESSAGE}::__construct");
    let locator_value = argument(arguments, 0, "handlersLocator");
    let locator = locator_value
        .as_object()
        .and_then(|object| object.downcast_ref::<HandlersLocatorObject>())
        .map(|object| Arc::clone(&object.0))
        .ok_or_else(|| {
            type_error(
                &method,
                1,
                "handlersLocator",
                "Symfony\\Component\\Messenger\\Handler\\HandlersLocatorInterface",
                &locator_value,
            )
        })?;
    let allow_no_handlers = argument(arguments, 1, "allowNoHandlers").is_truthy();
    let clock = argument(arguments, 2, "clock")
        .as_object()
        .filter(|object| object.instance_of(CLOCK_INTERFACE))
        .map(|_| symfony_clock::Clock::get());
    Ok(MiddlewareObject::logger_aware(
        HANDLE_MESSAGE,
        move |logger| {
            let mut middleware = HandleMessageMiddleware::new(locator, allow_no_handlers, clock);
            if let Some(logger) = logger {
                middleware.set_logger(logger);
            }
            Arc::new(middleware)
        },
    ))
}

/// A handler service as the bus calls it: an invokable object whose
/// `__invoke()` is `handler`.
pub struct HandlerObject {
    class: &'static str,
    handler: HandlerFn,
}

impl fmt::Debug for HandlerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("HandlerObject").field(&self.class).finish()
    }
}

impl HandlerObject {
    /// The handler object of the class `class`, as a PHP value.
    pub fn value(class: &'static str, handler: HandlerFn) -> Value {
        Value::new_object(Self { class, handler })
    }
}

impl PhpObject for HandlerObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("__invoke").then(|| {
            (self.handler)(arguments).map_err(|e| {
                let mut thrown = Thrown::new(e.class(), "", 0);
                thrown.message = e.message();
                thrown
            })
        })
    }
}

/// A handler descriptor service.
#[derive(Debug, Clone)]
struct HandlerDescriptorObject(HandlerDescriptor);

impl PhpObject for HandlerDescriptorObject {
    fn class(&self) -> &str {
        HandlerDescriptor::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The handler descriptor a PHP value holds, if it is one.
pub fn handler_descriptor_of(value: &Value) -> Option<HandlerDescriptor> {
    let object = value
        .as_object()?
        .downcast_ref::<HandlerDescriptorObject>()?;
    Some(object.0.clone())
}

/// `new HandlerDescriptor($handler, $options)`: the name is PHP's
/// `Class::__invoke` of an invokable object, `Closure` of a closure.
fn new_handler_descriptor(arguments: &PhpArray) -> Result<Value> {
    let handler = argument(arguments, 0, "handler");
    let options = argument(arguments, 1, "options")
        .as_array()
        .cloned()
        .unwrap_or_default();
    let descriptor = if let Some(object) = handler
        .as_object()
        .and_then(|object| object.downcast_ref::<HandlerObject>())
    {
        HandlerDescriptor::new(
            format!("{}::__invoke", object.class),
            Arc::clone(&object.handler),
            options,
        )
    } else if Closure::from_value(&handler).is_some() {
        let closure = handler;
        HandlerDescriptor::closure(
            move |arguments| {
                Closure::from_value(&closure)
                    .map_or(Ok(Value::Null), |c| c.invoke(arguments))
                    .map_err(|e| {
                        Arc::new(Thrown::new(e.class(), e.message(), e.code()))
                            as crate::exception::Throwable
                    })
            },
            options,
        )
    } else if let Some(object) = handler.as_object().cloned() {
        let class = object.class().to_owned();
        HandlerDescriptor::new(
            format!("{class}::__invoke"),
            Arc::new(
                move |arguments: &[Value]| match object.call_method("__invoke", arguments) {
                    Some(Ok(value)) => Ok(value),
                    Some(Err(thrown)) => Err(Arc::new(thrown) as crate::exception::Throwable),
                    None => Err(Arc::new(Thrown::new(
                        "Error",
                        format!("Object of type {class} is not callable"),
                        0,
                    )) as crate::exception::Throwable),
                },
            ),
            options,
        )
    } else {
        return Err(type_error(
            &format!("{}::__construct", HandlerDescriptor::CLASS),
            1,
            "handler",
            "callable",
            &handler,
        ));
    };
    Ok(Value::new_object(HandlerDescriptorObject(descriptor)))
}

/// Adds `class` to `registry` with `constructor`, keeping what the
/// registry knows of it.
fn add(registry: &mut ClassRegistry, class: &str, constructor: fn(&PhpArray) -> Result<Value>) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of `MessengerPass` (for
/// `FrameworkBundle::build()`), the buses, the middleware,
/// the locators, the handler descriptors and (feature `data-collector`)
/// the collector.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, super::MessengerPass::CLASS, |_| {
        Ok(
            symfony_dependency_injection::compiler::Pass::new(super::MessengerPass::new())
                .to_value(),
        )
    });
    add(registry, MESSAGE_BUS, new_message_bus);
    add(
        registry,
        TraceableMessageBus::CLASS,
        new_traceable_message_bus,
    );
    add(registry, ADD_DEFAULT_STAMPS, |_| {
        Ok(simple_middleware(
            ADD_DEFAULT_STAMPS,
            Arc::new(AddDefaultStampsMiddleware::new()),
        ))
    });
    add(registry, ADD_BUS_NAME_STAMP, |a| {
        Ok(new_add_bus_name_stamp(a))
    });
    add(registry, RejectRedeliveredMessageMiddleware::CLASS, |_| {
        Ok(simple_middleware(
            RejectRedeliveredMessageMiddleware::CLASS,
            Arc::new(RejectRedeliveredMessageMiddleware::new()),
        ))
    });
    add(registry, DISPATCH_AFTER_CURRENT_BUS, |_| {
        Ok(simple_middleware(
            DISPATCH_AFTER_CURRENT_BUS,
            Arc::new(DispatchAfterCurrentBusMiddleware::new()),
        ))
    });
    add(registry, FAILED_MESSAGE_PROCESSING, |a| {
        let names = optional_strings(a, 0, "failureTransportNames");
        Ok(simple_middleware(
            FAILED_MESSAGE_PROCESSING,
            Arc::new(FailedMessageProcessingMiddleware::new(names)),
        ))
    });
    add(registry, DecodeFailedMessageMiddleware::CLASS, |a| {
        Ok(new_decode_failed_message(a))
    });
    add(registry, SENDERS_LOCATOR, |a| Ok(new_senders_locator(a)));
    add(registry, SEND_MESSAGE, new_send_message);
    add(registry, HANDLERS_LOCATOR, |a| Ok(new_handlers_locator(a)));
    add(registry, HANDLE_MESSAGE, new_handle_message);
    add(registry, HandlerDescriptor::CLASS, new_handler_descriptor);
    add(registry, TRANSPORT_FACTORY, |a| {
        Ok(transport::new_transport_factory(a))
    });
    add(
        registry,
        SYNC_TRANSPORT_FACTORY,
        transport::new_sync_transport_factory,
    );
    add(registry, IN_MEMORY_TRANSPORT_FACTORY, |a| {
        Ok(transport::new_in_memory_transport_factory(a))
    });
    add(registry, ROUTABLE_MESSAGE_BUS, |a| {
        Ok(transport::new_routable_message_bus(a))
    });
    add(
        registry,
        crate::transport::serialization::PhpSerializer::CLASS,
        |_| Ok(transport::new_php_serializer()),
    );
    add(
        registry,
        crate::transport::serialization::SigningSerializer::CLASS,
        new_signing_serializer,
    );
    stamps::register_classes(registry);
    #[cfg(feature = "serializer")]
    add(registry, SERIALIZER, transport::new_serializer);
    #[cfg(feature = "lock")]
    add(
        registry,
        crate::middleware::DeduplicateMiddleware::CLASS,
        new_deduplicate,
    );
    #[cfg(feature = "console")]
    add(
        registry,
        crate::run_command::RunCommandMessage::CLASS,
        new_run_command_message,
    );
    #[cfg(feature = "data-collector")]
    collector::register_classes(registry);
}

/// The `data_collector.messenger` service (feature `data-collector`).
#[cfg(feature = "data-collector")]
mod collector {
    use std::sync::Arc;

    use php_value::{Thrown, Value};
    use symfony_dependency_injection::class_metadata::ClassRegistry;
    use symfony_http_kernel::profiler::collector::collector;
    use symfony_http_kernel::profiler::services::{
        LATE_COLLECTOR, collector_value_with_methods, register_collector_class,
    };

    use super::{add, traceable_bus_of};
    use crate::TraceableMessageBus;
    use crate::data_collector::MessengerDataCollector;

    /// `new MessengerDataCollector()`, with `registerBus()`.
    fn new_messenger_data_collector() -> Value {
        collector_value_with_methods(
            MessengerDataCollector::CLASS,
            collector(Box::new(MessengerDataCollector::new())),
            LATE_COLLECTOR,
            &["registerBus"],
            Arc::new(|name, arguments, collector| {
                if !name.eq_ignore_ascii_case("registerBus") {
                    return None;
                }
                let bus_name = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map_or_default(|s| s.to_string_lossy().into_owned());
                let given = arguments.get(1).cloned().unwrap_or_default();
                let Some(bus) = traceable_bus_of(&given) else {
                    return Some(Err(Thrown::new(
                        "TypeError",
                        format!(
                            "{}::registerBus(): Argument #2 ($bus) must be of type {}, {} given",
                            MessengerDataCollector::CLASS,
                            TraceableMessageBus::CLASS,
                            given.debug_type()
                        ),
                        0,
                    )));
                };
                if let Some(messenger) = collector
                    .as_any_mut()
                    .downcast_mut::<MessengerDataCollector>()
                {
                    messenger.register_bus(&bus_name, bus);
                }
                Some(Ok(Value::Null))
            }),
        )
    }

    /// Declares the collector's constructor, and its class to the
    /// profiler storages.
    pub(super) fn register_classes(registry: &mut ClassRegistry) {
        register_collector_class(
            MessengerDataCollector::CLASS,
            Arc::new(|data| Box::new(MessengerDataCollector::from_serialized(data))),
        );
        add(registry, MessengerDataCollector::CLASS, |_| {
            Ok(new_messenger_data_collector())
        });
    }
}
