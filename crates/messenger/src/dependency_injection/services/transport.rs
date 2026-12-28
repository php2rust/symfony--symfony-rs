//! The run-time transport services of `FrameworkBundle`'s
//! `messenger.php`: the transport serializers
//! (`messenger.transport.native_php_serializer`, and with feature
//! `serializer` a `Serializer` made without arguments), the transport
//! factories (`messenger.transport_factory`, the `sync://` and
//! `in-memory://` factories) and `messenger.routable_message_bus`.
//!
//! A transport factory service is a [`TransportFactoryObject`]: its
//! `createTransport()` (the factory of each transport service) gives a
//! [`TransportObject`]. `TransportFactory` reads its factories from the
//! container's `IteratorArgument`, one at a time until one supports the
//! DSN, as PHP's `foreach` does. The container cannot give an iterator's
//! services while it makes a service, and a transport service is made by
//! `createTransport()`: so its `createTransport()` gives a transport that
//! is made at its first use (where PHP makes it at once).
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::logger_object::logger_of;
use symfony_event_dispatcher::dependency_injection::dispatcher_of;

use super::{
    LocatorContainer, SerializerObject, argument, bus_of, iterable_values, serializer_of,
    type_error,
};
use crate::MessageBusInterface;
use crate::routable_message_bus::RoutableMessageBus;
use crate::transport::in_memory::{InMemoryTransport, InMemoryTransportFactory};
use crate::transport::receiver::ReceiverInterface;
use crate::transport::sender::SenderInterface;
use crate::transport::serialization::PhpSerializer;
use crate::transport::sync::SyncTransportFactory;
use crate::transport::{Transport, TransportFactory, TransportFactoryInterface};

/// `TransportInterface::class`.
pub const TRANSPORT_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\TransportInterface";
/// `TransportFactoryInterface::class`.
pub const TRANSPORT_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\TransportFactoryInterface";
/// `TransportFactory::class`.
pub const TRANSPORT_FACTORY: &str = "Symfony\\Component\\Messenger\\Transport\\TransportFactory";
/// `SyncTransportFactory::class`.
pub const SYNC_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Transport\\Sync\\SyncTransportFactory";
/// `InMemoryTransportFactory::class`.
pub const IN_MEMORY_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Transport\\InMemory\\InMemoryTransportFactory";
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";
/// `RoutableMessageBus::class`.
pub const ROUTABLE_MESSAGE_BUS: &str = "Symfony\\Component\\Messenger\\RoutableMessageBus";
/// `Serializer::class` (the transport serializer).
pub const SERIALIZER: &str = "Symfony\\Component\\Messenger\\Transport\\Serialization\\Serializer";

const TRANSPORT_INTERFACES: [&str; 3] = [
    TRANSPORT_INTERFACE,
    "Symfony\\Component\\Messenger\\Transport\\Receiver\\ReceiverInterface",
    "Symfony\\Component\\Messenger\\Transport\\Sender\\SenderInterface",
];

/// A transport service: a transport, or the call of a
/// `TransportFactory` that makes it at first use.
pub struct TransportObject {
    state: TransportState,
}

enum TransportState {
    Ready(String, Transport),
    Pending(Pending),
}

/// `createTransport($dsn, $options, $serializer)` of a factory that
/// reads its factories from the container: made at first use, as the
/// container cannot give the factories while it makes the transport
/// service.
struct Pending {
    factory: Arc<Factory>,
    dsn: String,
    options: PhpArray,
    serializer: Arc<dyn crate::transport::serialization::SerializerInterface>,
    made: OnceLock<(String, Transport)>,
}

impl Pending {
    fn get(&self) -> std::result::Result<&(String, Transport), Thrown> {
        if let Some(made) = self.made.get() {
            return Ok(made);
        }
        let transport = self
            .factory
            .get()
            .create_transport(&self.dsn, &self.options, Arc::clone(&self.serializer))
            .map_err(|error| crate::exception::to_thrown(&error))?;
        Ok(self.made.get_or_init(|| (transport.class(), transport)))
    }
}

impl fmt::Debug for TransportObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.state {
            TransportState::Ready(class, _) => {
                f.debug_tuple("TransportObject").field(class).finish()
            }
            TransportState::Pending(pending) => f
                .debug_struct("TransportObject")
                .field("dsn", &pending.dsn)
                .finish_non_exhaustive(),
        }
    }
}

impl TransportObject {
    /// The transport `transport` as a PHP value of its class.
    pub fn value(transport: Transport) -> Value {
        Value::new_object(Self {
            state: TransportState::Ready(transport.class(), transport),
        })
    }

    /// The transport, if it is made: one that was never used has nothing
    /// to close.
    fn made(&self) -> Option<&Transport> {
        match &self.state {
            TransportState::Ready(_, transport) => Some(transport),
            TransportState::Pending(pending) => pending.made.get().map(|(_, made)| made),
        }
    }

    /// The transport, made now if it is pending.
    ///
    /// # Errors
    ///
    /// What making it threw.
    pub fn transport(&self) -> std::result::Result<Transport, Thrown> {
        match &self.state {
            TransportState::Ready(_, transport) => Ok(Arc::clone(transport)),
            TransportState::Pending(pending) => pending.get().map(|(_, t)| Arc::clone(t)),
        }
    }
}

/// The in-memory transport `transport` is, if it is one.
pub fn in_memory_transport(transport: &Transport) -> Option<Arc<InMemoryTransport>> {
    let transport: Arc<dyn std::any::Any + Send + Sync> = Arc::clone(transport) as _;
    transport.downcast::<InMemoryTransport>().ok()
}

impl PhpObject for TransportObject {
    /// Only an in-memory transport can be cloned (tests keep a copy of
    /// its messages).
    fn deep_clone(
        &self,
        _: &mut DeepCloner,
    ) -> std::result::Result<php2rs_compatibility_tools::value::value::Object, NotInstantiable>
    {
        let transport = self
            .transport()
            .map_err(|error| NotInstantiable(error.message))?;
        in_memory_transport(&transport)
            .and_then(|transport| {
                Self::value(Arc::new((*transport).clone()))
                    .as_object()
                    .cloned()
            })
            .ok_or_else(|| NotInstantiable::of_type(&transport.class()))
    }

    fn class(&self) -> &str {
        match &self.state {
            TransportState::Ready(class, _) => class,
            // the interface while the transport cannot be made yet
            TransportState::Pending(pending) => pending
                .get()
                .map_or(TRANSPORT_INTERFACE, |(class, _)| class.as_str()),
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        TRANSPORT_INTERFACES
            .iter()
            .any(|i| i.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        let is_closeable = self
            .made()
            .is_some_and(|transport| transport.as_closeable().is_some());
        if is_closeable {
            vec!["close".to_owned()]
        } else {
            Vec::new()
        }
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("close") {
            return None;
        }
        let close = self.made()?.as_closeable()?.close();
        Some(
            close
                .map(|()| Value::Null)
                .map_err(|error| crate::exception::to_thrown(&error)),
        )
    }
}

/// The transport a PHP value holds, if it is a transport service (made
/// now if it is pending; `None` if making it throws).
pub fn transport_of(value: &Value) -> Option<Transport> {
    let object = value.as_object()?.downcast_ref::<TransportObject>()?;
    object.transport().ok()
}

/// The receiver a PHP value holds, if it is a transport service.
pub fn receiver_of(value: &Value) -> Option<Arc<dyn ReceiverInterface>> {
    transport_of(value).map(|transport| transport as Arc<dyn ReceiverInterface>)
}

/// The sender a PHP value holds, if it is a transport service.
pub(super) fn transport_sender_of(value: &Value) -> Option<Arc<dyn SenderInterface>> {
    transport_of(value).map(|transport| transport as Arc<dyn SenderInterface>)
}

/// The factories of a transport factory service: given, or read from
/// an iterable argument at each call.
enum Factory {
    Given(Arc<dyn TransportFactoryInterface>),
    Lazy(Value),
}

impl Factory {
    fn get(&self) -> Arc<dyn TransportFactoryInterface> {
        match self {
            Self::Given(factory) => Arc::clone(factory),
            Self::Lazy(factories) => Arc::new(LazyTransportFactory(factories.clone())),
        }
    }
}

/// `TransportFactory` over an iterable argument: as PHP's `foreach`,
/// each factory is made when the loop reaches it, and the loop stops at
/// the first one that supports the DSN.
struct LazyTransportFactory(Value);

impl LazyTransportFactory {
    /// The first factory that supports the DSN, or what making a factory
    /// threw.
    fn find(
        &self,
        dsn: &str,
        options: &PhpArray,
    ) -> std::result::Result<Option<Arc<dyn TransportFactoryInterface>>, Thrown> {
        let thrown = |e: &symfony_dependency_injection::exception::Error| {
            Thrown::new(e.class(), e.message(), e.code())
        };
        let values: Box<dyn Iterator<Item = std::result::Result<Value, Thrown>>> =
            if let Some(generator) = symfony_dependency_injection::object::downcast::<
                symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator,
            >(&self.0)
            {
                Box::new(
                    generator
                        .get_iterator()
                        .map(move |item| item.map(|(_, value)| value).map_err(|e| thrown(&e))),
                )
            } else {
                Box::new(
                    iterable_values(&self.0)
                        .unwrap_or_default()
                        .into_iter()
                        .map(Ok),
                )
            };
        for value in values {
            let value = value?;
            let factory = transport_factory_of(&value).ok_or_else(|| {
                Thrown::new(
                    "TypeError",
                    format!(
                        "{TRANSPORT_FACTORY}: a factory must be of type {TRANSPORT_FACTORY_INTERFACE}, {} given",
                        value.debug_type()
                    ),
                    0,
                )
            })?;
            if factory.supports(dsn, options) {
                return Ok(Some(factory));
            }
        }
        Ok(None)
    }
}

impl TransportFactoryInterface for LazyTransportFactory {
    fn create_transport(
        &self,
        dsn: &str,
        options: &PhpArray,
        serializer: Arc<dyn crate::transport::serialization::SerializerInterface>,
    ) -> crate::exception::Result<Transport> {
        match self.find(dsn, options) {
            Ok(Some(factory)) => factory.create_transport(dsn, options, serializer),
            // no factory: TransportFactory's message
            Ok(None) => {
                TransportFactory::new(Vec::new()).create_transport(dsn, options, serializer)
            }
            Err(thrown) => Err(Arc::new(thrown)),
        }
    }

    /// Whether a factory supports the DSN; `false` when making one
    /// throws.
    fn supports(&self, dsn: &str, options: &PhpArray) -> bool {
        matches!(self.find(dsn, options), Ok(Some(_)))
    }
}

/// A transport factory service: `createTransport($dsn, $options,
/// $serializer)` and `supports($dsn, $options)`.
pub struct TransportFactoryObject {
    class: String,
    factory: Arc<Factory>,
    /// The factory with `ResetInterface::reset()`, when it is one.
    in_memory: Option<Arc<InMemoryTransportFactory>>,
}

impl fmt::Debug for TransportFactoryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TransportFactoryObject")
            .field(&self.class)
            .finish()
    }
}

impl TransportFactoryObject {
    /// The transport factory `factory` of the class `class`, as a PHP
    /// value.
    pub fn value(class: impl Into<String>, factory: Arc<dyn TransportFactoryInterface>) -> Value {
        Value::new_object(Self {
            class: class.into(),
            factory: Arc::new(Factory::Given(factory)),
            in_memory: None,
        })
    }

    fn create_transport(&self, arguments: &[Value]) -> std::result::Result<Value, Thrown> {
        let method = format!("{}::createTransport", self.class);
        let dsn = match arguments.first() {
            Some(Value::String(dsn)) => dsn.to_string_lossy().into_owned(),
            other => {
                return Err(thrown_type_error(&method, 1, "dsn", "string", other));
            }
        };
        let options = match arguments.get(1) {
            Some(Value::Array(options)) => options.clone(),
            other => {
                return Err(thrown_type_error(&method, 2, "options", "array", other));
            }
        };
        let Some(serializer) = arguments.get(2).and_then(serializer_of) else {
            return Err(thrown_type_error(
                &method,
                3,
                "serializer",
                "Symfony\\Component\\Messenger\\Transport\\Serialization\\SerializerInterface",
                arguments.get(2),
            ));
        };
        if let Factory::Lazy(_) = &*self.factory {
            return Ok(Value::new_object(TransportObject {
                state: TransportState::Pending(Pending {
                    factory: Arc::clone(&self.factory),
                    dsn,
                    options,
                    serializer,
                    made: OnceLock::new(),
                }),
            }));
        }
        self.factory
            .get()
            .create_transport(&dsn, &options, serializer)
            .map(TransportObject::value)
            .map_err(|error| crate::exception::to_thrown(&error))
    }
}

fn thrown_type_error(
    method: &str,
    position: i64,
    name: &str,
    expected: &str,
    given: Option<&Value>,
) -> Thrown {
    let given = given.cloned().unwrap_or_default();
    Thrown::new(
        "TypeError",
        type_error(method, position, name, expected, &given).to_string(),
        0,
    )
}

impl PhpObject for TransportFactoryObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        TRANSPORT_FACTORY_INTERFACE.eq_ignore_ascii_case(class)
            || self.in_memory.is_some() && RESET_INTERFACE.eq_ignore_ascii_case(class)
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = vec!["createTransport".to_owned(), "supports".to_owned()];
        if self.in_memory.is_some() {
            methods.push("reset".to_owned());
        }
        methods
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("createTransport") {
            Some(self.create_transport(arguments))
        } else if name.eq_ignore_ascii_case("supports") {
            let dsn = arguments
                .first()
                .and_then(Value::as_string)
                .map_or_else(String::new, |dsn| dsn.to_string_lossy().into_owned());
            let options = arguments
                .get(1)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            Some(Ok(Value::Bool(self.factory.get().supports(&dsn, &options))))
        } else if name.eq_ignore_ascii_case("reset")
            && let Some(factory) = &self.in_memory
        {
            factory.reset();
            Some(Ok(Value::Null))
        } else {
            None
        }
    }
}

/// The transport factory a PHP value holds, if it is a transport
/// factory service.
pub fn transport_factory_of(value: &Value) -> Option<Arc<dyn TransportFactoryInterface>> {
    let object = value
        .as_object()?
        .downcast_ref::<TransportFactoryObject>()?;
    Some(object.factory.get())
}

/// `new TransportFactory($factories)`.
pub(super) fn new_transport_factory(arguments: &PhpArray) -> Value {
    Value::new_object(TransportFactoryObject {
        class: TRANSPORT_FACTORY.to_owned(),
        factory: Arc::new(Factory::Lazy(argument(arguments, 0, "factories"))),
        in_memory: None,
    })
}

/// `new SyncTransportFactory($messageBus, $retryStrategyLocator,
/// $failureSenderLocator, $eventDispatcher, $logger)`.
pub(super) fn new_sync_transport_factory(arguments: &PhpArray) -> Result<Value> {
    let bus = argument(arguments, 0, "messageBus");
    let Some(bus) = bus_of(&bus) else {
        return Err(type_error(
            "Symfony\\Component\\Messenger\\Transport\\Sync\\SyncTransportFactory::__construct",
            1,
            "messageBus",
            super::MESSAGE_BUS_INTERFACE,
            &bus,
        ));
    };
    let mut factory = SyncTransportFactory::new(bus);
    let retry_strategies = argument(arguments, 1, "retryStrategyLocator");
    if !retry_strategies.is_null() {
        factory = factory.with_retry_strategy_locator(Arc::new(LocatorContainer {
            locator: retry_strategies,
            convert: super::retry_strategy_of,
        }));
    }
    let failure_senders = argument(arguments, 2, "failureSenderLocator");
    if !failure_senders.is_null() {
        factory = factory.with_failure_sender_locator(Arc::new(LocatorContainer {
            locator: failure_senders,
            convert: super::sender_of,
        }));
    }
    if let Some(dispatcher) = dispatcher_of(&argument(arguments, 3, "eventDispatcher")) {
        factory = factory.with_event_dispatcher(dispatcher);
    }
    if let Some(logger) = logger_of(&argument(arguments, 4, "logger")) {
        factory = factory.with_logger(Arc::new(super::ServiceLogger(logger)));
    }
    Ok(TransportFactoryObject::value(
        SYNC_TRANSPORT_FACTORY,
        Arc::new(factory),
    ))
}

/// `new InMemoryTransportFactory($clock)`.
pub(super) fn new_in_memory_transport_factory(arguments: &PhpArray) -> Value {
    let clock = symfony_clock::object::clock_of(&argument(arguments, 0, "clock"))
        .map(|clock| clock as Arc<dyn symfony_clock::PsrClockInterface>);
    let factory = Arc::new(InMemoryTransportFactory::new(clock));
    Value::new_object(TransportFactoryObject {
        class: IN_MEMORY_TRANSPORT_FACTORY.to_owned(),
        factory: Arc::new(Factory::Given(factory.clone())),
        in_memory: Some(factory),
    })
}

/// `new RoutableMessageBus($busLocator, $fallbackBus)`.
pub(super) fn new_routable_message_bus(arguments: &PhpArray) -> Value {
    let locator: Arc<dyn crate::container::ContainerInterface<dyn MessageBusInterface>> =
        Arc::new(LocatorContainer {
            locator: argument(arguments, 0, "busLocator"),
            convert: bus_of,
        });
    let fallback = bus_of(&argument(arguments, 1, "fallbackBus"));
    super::MessageBusObject::routable(Arc::new(RoutableMessageBus::new(locator, fallback)))
}

/// `new PhpSerializer()`.
pub(super) fn new_php_serializer() -> Value {
    SerializerObject::php(Arc::new(PhpSerializer::new()))
}

/// `new Serializer($serializer, $format, $context, $typeToClassMap)`:
/// `Serializer::create()`'s serializer when none is given.
#[cfg(feature = "serializer")]
pub(super) fn new_serializer(arguments: &PhpArray) -> Result<Value> {
    use symfony_dependency_injection::bundle_support::config;
    use symfony_dependency_injection::bundle_support::service::string_argument;

    let given = argument(arguments, 0, "serializer");
    let serializer = if given.is_null() {
        None
    } else {
        let component = symfony_serializer::dependency_injection::component_of(&given);
        Some(component.ok_or_else(|| {
            type_error(
                &format!("{SERIALIZER}::__construct"),
                1,
                "serializer",
                "?Symfony\\Component\\Serializer\\SerializerInterface",
                &given,
            )
        })?)
    };
    let format = string_argument(arguments, 1, "format").unwrap_or_else(|| "json".to_owned());
    let context = argument(arguments, 2, "context")
        .as_array()
        .cloned()
        .unwrap_or_default();
    let type_to_class_map = argument(arguments, 3, "typeToClassMap")
        .as_array()
        .map_or_default(|map| {
            map.iter()
                .map(|(r#type, class)| (config::key(r#type), config::string(class)))
                .collect()
        });
    let serializer = crate::transport::serialization::Serializer::new(
        serializer,
        &format,
        context,
        type_to_class_map,
    )
    .map_err(|error| super::components::constructor_error(&error))?;
    Ok(SerializerObject::value(SERIALIZER, Arc::new(serializer)))
}
