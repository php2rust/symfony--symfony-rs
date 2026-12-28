//! What the transports' services are made with: the retry and cooldown
//! strategies, the outbox senders, the inboxes, the interop and claim
//! check serializers with their stamp header mappers, the failed message
//! repository and the handler of `RedispatchMessage`.
//!
//! A strategy, an inbox or a stamp header mapper of an application is a
//! container service made with [`retry_strategy_value`],
//! [`cooldown_strategy_value`], [`inbox_value`] or
//! [`stamp_header_mapper_value`].
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_cache::adapter::AdapterInterface;
use symfony_cache::dependency_injection::pool_of;
use symfony_dependency_injection::bundle_support::Service;
use symfony_dependency_injection::bundle_support::service::string_argument;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_locator::ServiceLocator;

use super::{
    HandlerObject, LocatorContainer, SERIALIZER_INTERFACE, SenderObject, SerializerObject, add,
    argument, bus_of, iterable_values, middleware, php_serializer_of, sender_of, serializer_of,
    transport, type_error,
};
use crate::container::{ContainerInterface, ServiceProviderInterface};
use crate::cooldown::{CooldownStrategyInterface, MultiplierCooldownStrategy};
use crate::failure::{FailedMessageRepository, FailureTransports};
use crate::handler::redispatch_message_handler::RedispatchMessageHandler;
use crate::inbox::InboxInterface;
use crate::redispatch_message::RedispatchMessage;
use crate::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use crate::transport::outbox_sender::OutboxSender;
use crate::transport::receiver::ReceiverInterface;
use crate::transport::serialization::{
    ClaimCheckPool, ClaimCheckSerializer, IdentityStampHeaderMapper, InteropSerializer,
    StampHeaderMapperInterface,
};

const RETRY_STRATEGY_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Retry\\RetryStrategyInterface";
const MULTIPLIER_RETRY_STRATEGY: &str =
    "Symfony\\Component\\Messenger\\Retry\\MultiplierRetryStrategy";
const COOLDOWN_STRATEGY_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Cooldown\\CooldownStrategyInterface";
const INBOX_INTERFACE: &str = "Symfony\\Component\\Messenger\\Inbox\\InboxInterface";
const STAMP_HEADER_MAPPER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\StampHeaderMapperInterface";

/// What a constructor of the component threw.
pub(super) fn constructor_error(error: &crate::exception::Throwable) -> Error {
    Error::new(
        ErrorKind::Other(error.class()),
        error.message().to_string_lossy().into_owned(),
    )
}

/// A retry strategy of the class `class`, as a PHP value.
pub fn retry_strategy_value(
    class: impl Into<String>,
    strategy: Arc<dyn RetryStrategyInterface>,
) -> Value {
    Service::new(class, strategy)
        .implementing(&[RETRY_STRATEGY_INTERFACE])
        .into_value()
}

/// The retry strategy a PHP value holds, if it is one.
pub fn retry_strategy_of(value: &Value) -> Option<Arc<dyn RetryStrategyInterface>> {
    Service::<Arc<dyn RetryStrategyInterface>>::of(value).cloned()
}

/// A cooldown strategy of the class `class`, as a PHP value.
pub fn cooldown_strategy_value(
    class: impl Into<String>,
    strategy: Arc<dyn CooldownStrategyInterface>,
) -> Value {
    Service::new(class, strategy)
        .implementing(&[COOLDOWN_STRATEGY_INTERFACE])
        .into_value()
}

/// The cooldown strategy a PHP value holds, if it is one.
pub fn cooldown_strategy_of(value: &Value) -> Option<Arc<dyn CooldownStrategyInterface>> {
    Service::<Arc<dyn CooldownStrategyInterface>>::of(value).cloned()
}

/// An inbox of the class `class`, as a PHP value.
pub fn inbox_value(class: impl Into<String>, inbox: Arc<dyn InboxInterface>) -> Value {
    Service::new(class, inbox)
        .implementing(&[INBOX_INTERFACE])
        .into_value()
}

/// The inbox a PHP value holds, if it is one.
pub fn inbox_of(value: &Value) -> Option<Arc<dyn InboxInterface>> {
    Service::<Arc<dyn InboxInterface>>::of(value).cloned()
}

/// A stamp header mapper of the class `class`, as a PHP value.
pub fn stamp_header_mapper_value(
    class: impl Into<String>,
    mapper: Arc<dyn StampHeaderMapperInterface>,
) -> Value {
    Service::new(class, mapper)
        .implementing(&[STAMP_HEADER_MAPPER_INTERFACE])
        .into_value()
}

/// The stamp header mapper a PHP value holds, if it is one.
pub fn stamp_header_mapper_of(value: &Value) -> Option<Arc<dyn StampHeaderMapperInterface>> {
    Service::<Arc<dyn StampHeaderMapperInterface>>::of(value).cloned()
}

/// An `int` argument at `position`, or its default.
fn int(arguments: &PhpArray, position: i64, name: &str, default: i64) -> i64 {
    match argument(arguments, position, name) {
        Value::Null => default,
        value => php2rs_compatibility_tools::value::ops::to_int(&value),
    }
}

/// A `float` argument at `position`, or its default.
fn float(arguments: &PhpArray, position: i64, name: &str, default: f64) -> f64 {
    match argument(arguments, position, name) {
        Value::Null => default,
        value => php2rs_compatibility_tools::value::ops::to_float(&value),
    }
}

/// `new MultiplierRetryStrategy($maxRetries, $delayMilliseconds,
/// $multiplier, $maxDelayMilliseconds, $jitter)`.
fn new_multiplier_retry_strategy(arguments: &PhpArray) -> Result<Value> {
    let strategy = MultiplierRetryStrategy::new(
        int(arguments, 0, "maxRetries", 3),
        int(arguments, 1, "delayMilliseconds", 1000),
        float(arguments, 2, "multiplier", 1.0),
        int(arguments, 3, "maxDelayMilliseconds", 0),
        float(arguments, 4, "jitter", 0.1),
    )
    .map_err(|e| constructor_error(&e))?;
    Ok(retry_strategy_value(
        MULTIPLIER_RETRY_STRATEGY,
        Arc::new(strategy),
    ))
}

/// `new MultiplierCooldownStrategy($failureThreshold, $delayMilliseconds,
/// $multiplier, $maxDelayMilliseconds, $jitter, $logger, $clock)`.
fn new_multiplier_cooldown_strategy(arguments: &PhpArray) -> Result<Value> {
    let mut strategy = MultiplierCooldownStrategy::new(
        int(arguments, 0, "failureThreshold", 5),
        int(arguments, 1, "delayMilliseconds", 1000),
        float(arguments, 2, "multiplier", 2.0),
        int(arguments, 3, "maxDelayMilliseconds", 60_000),
        float(arguments, 4, "jitter", 0.1),
    )
    .map_err(|e| constructor_error(&e))?
    .with_logger(logger_of(&argument(arguments, 5, "logger")));
    if let Some(clock) = symfony_clock::object::clock_of(&argument(arguments, 6, "clock")) {
        strategy = strategy.with_clock(clock);
    }
    Ok(cooldown_strategy_value(
        MultiplierCooldownStrategy::CLASS,
        Arc::new(strategy),
    ))
}

/// `new OutboxSender($target, $outbox, $targetName, $outboxName,
/// $failureTransportName)`.
fn new_outbox_sender(arguments: &PhpArray) -> Result<Value> {
    let sender = |position: i64, name: &str| {
        let value = argument(arguments, position, name);
        sender_of(&value).ok_or_else(|| {
            type_error(
                &format!("{}::__construct", OutboxSender::CLASS),
                position + 1,
                name,
                "Symfony\\Component\\Messenger\\Transport\\Sender\\SenderInterface",
                &value,
            )
        })
    };
    let sender = OutboxSender::new(
        sender(0, "target")?,
        sender(1, "outbox")?,
        string_argument(arguments, 2, "targetName").unwrap_or_default(),
        string_argument(arguments, 3, "outboxName").unwrap_or_default(),
        string_argument(arguments, 4, "failureTransportName"),
    );
    Ok(SenderObject::value(OutboxSender::CLASS, Arc::new(sender)))
}

/// The serializer argument at position 0.
fn inner_serializer(
    arguments: &PhpArray,
    class: &str,
) -> Result<Arc<dyn crate::transport::serialization::SerializerInterface>> {
    let inner = argument(arguments, 0, "inner");
    serializer_of(&inner).ok_or_else(|| {
        type_error(
            &format!("{class}::__construct"),
            1,
            "inner",
            SERIALIZER_INTERFACE,
            &inner,
        )
    })
}

/// `new InteropSerializer($inner, $messageType, $stampHeaderMappers)`: a
/// closure as the message type is not ported.
fn new_interop_serializer(arguments: &PhpArray) -> Result<Value> {
    use crate::transport::serialization::MessageType;

    let class = InteropSerializer::CLASS;
    let message_type = match argument(arguments, 1, "messageType") {
        Value::Null => None,
        Value::String(name) => Some(MessageType::Name(name.to_string_lossy().into_owned())),
        other => {
            return Err(type_error(
                &format!("{class}::__construct"),
                2,
                "messageType",
                "?string",
                &other,
            ));
        }
    };
    let mut serializer = InteropSerializer::new(inner_serializer(arguments, class)?, message_type);
    let mappers = argument(arguments, 2, "stampHeaderMappers");
    if !mappers.is_null() {
        serializer = serializer.with_stamp_header_mappers(vec![Arc::new(LazyMappers(mappers))]);
    }
    Ok(SerializerObject::value(class, Arc::new(serializer)))
}

/// The stamp header mappers of the container, read at each use: the
/// container cannot give an iterator's services while it makes the
/// serializer.
struct LazyMappers(Value);

impl LazyMappers {
    fn mappers(&self) -> Vec<Arc<dyn StampHeaderMapperInterface>> {
        // the trait has no way to give the error of a mapper's creation
        iterable_values(&self.0)
            .unwrap_or_default()
            .iter()
            .filter_map(stamp_header_mapper_of)
            .collect()
    }
}

impl StampHeaderMapperInterface for LazyMappers {
    /// The headers of every mapper: the first one that maps a header
    /// wins.
    fn to_headers(&self, envelope: &crate::Envelope) -> PhpArray {
        let mut headers = PhpArray::new();
        for mapper in self.mappers() {
            headers.union(&mapper.to_headers(envelope));
        }
        headers
    }

    /// The stamps of every mapper: the first one that maps a stamp class
    /// wins.
    fn to_stamps(&self, headers: &PhpArray) -> Vec<crate::stamp::Stamp> {
        let mut stamps: Vec<crate::stamp::Stamp> = Vec::new();
        for mapper in self.mappers() {
            let known: Vec<String> = stamps
                .iter()
                .map(|stamp| stamp.class().to_owned())
                .collect();
            stamps.extend(
                mapper
                    .to_stamps(headers)
                    .into_iter()
                    .filter(|stamp| !known.iter().any(|class| class == stamp.class())),
            );
        }
        stamps
    }
}

/// A cache pool service as a pool of claims.
struct ClaimPool(Arc<dyn AdapterInterface>);

impl ClaimCheckPool for ClaimPool {
    fn claim(&self, id: &str) -> crate::exception::Result<Option<Value>> {
        ClaimCheckPool::claim(&*self.0, id)
    }

    fn store(&self, id: &str, data: Value) -> crate::exception::Result<bool> {
        ClaimCheckPool::store(&*self.0, id, data)
    }

    fn remove(&self, id: &str) -> crate::exception::Result<bool> {
        ClaimCheckPool::remove(&*self.0, id)
    }
}

/// `new ClaimCheckSerializer($inner, $pool, $maxSize)`.
fn new_claim_check_serializer(arguments: &PhpArray) -> Result<Value> {
    let class = ClaimCheckSerializer::CLASS;
    let inner = inner_serializer(arguments, class)?;
    let pool = argument(arguments, 1, "pool");
    let pool = pool_of(&pool).ok_or_else(|| {
        type_error(
            &format!("{class}::__construct"),
            2,
            "pool",
            "Psr\\Cache\\CacheItemPoolInterface",
            &pool,
        )
    })?;
    let max_size =
        php2rs_compatibility_tools::value::ops::to_int(&argument(arguments, 2, "maxSize"));
    let serializer = ClaimCheckSerializer::new(inner, Arc::new(ClaimPool(pool)), max_size)
        .map_err(|e| constructor_error(&e))?;
    Ok(SerializerObject::value(class, Arc::new(serializer)))
}

/// The failure transports of a service locator.
struct FailureTransportLocator(LocatorContainer<dyn ReceiverInterface>);

impl ContainerInterface<dyn ReceiverInterface> for FailureTransportLocator {
    fn has(&self, id: &str) -> bool {
        self.0.has(id)
    }

    fn get(&self, id: &str) -> Option<Arc<dyn ReceiverInterface>> {
        self.0.get(id)
    }
}

impl ServiceProviderInterface<dyn ReceiverInterface> for FailureTransportLocator {
    fn get_provided_services(&self) -> Vec<String> {
        downcast::<ServiceLocator>(&self.0.locator).map_or_default(|locator| {
            locator
                .get_provided_services()
                .into_iter()
                .map(|(id, _)| id)
                .collect()
        })
    }
}

/// The `ServiceProviderInterface $failureTransports` of a value.
pub(super) fn failure_transports(locator: Value) -> FailureTransports {
    Arc::new(FailureTransportLocator(LocatorContainer {
        locator,
        convert: transport::receiver_of,
    }))
}

/// `new FailedMessageRepository($failureTransports,
/// $globalFailureTransportName, $phpSerializer, $messageBus)`.
fn new_failed_message_repository(arguments: &PhpArray) -> Value {
    let repository = FailedMessageRepository::new(
        failure_transports(argument(arguments, 0, "failureTransports")),
        string_argument(arguments, 1, "globalFailureTransportName"),
        php_serializer_of(&argument(arguments, 2, "phpSerializer")),
        bus_of(&argument(arguments, 3, "messageBus")),
    );
    Service::new(FailedMessageRepository::CLASS, repository).into_value()
}

/// `new RedispatchMessageHandler($bus)`.
fn new_redispatch_message_handler(arguments: &PhpArray) -> Result<Value> {
    let class = RedispatchMessageHandler::CLASS;
    let handler =
        RedispatchMessageHandler::new(middleware::bus_argument(arguments, class, 0, "bus")?);
    Ok(HandlerObject::value(
        class,
        Arc::new(move |arguments: &[Value]| {
            let given = arguments.first().cloned().unwrap_or_default();
            match downcast::<RedispatchMessage>(&given) {
                Some(message) => handler.invoke(message),
                None => Err(Arc::new(php2rs_compatibility_tools::value::Thrown::new(
                    "TypeError",
                    format!(
                        "{class}::__invoke(): Argument #1 ($message) must be of type {}, {} given",
                        RedispatchMessage::CLASS,
                        given.debug_type()
                    ),
                    0,
                ))),
            }
        }),
    ))
}

/// The interfaces of the component, each with the interfaces it extends.
const INTERFACES: &[(&str, &[&str])] = &[
    ("Cooldown\\CooldownStrategyInterface", &[]),
    ("Execution\\MessageExecutionStrategyInterface", &[]),
    ("Handler\\BatchHandlerInterface", &[]),
    ("Handler\\HandlersLocatorInterface", &[]),
    ("Inbox\\InboxInterface", &[]),
    ("Message\\DefaultStampsProviderInterface", &[]),
    ("MessageBusInterface", &[]),
    ("Middleware\\MiddlewareInterface", &[]),
    ("Middleware\\StackInterface", &[]),
    ("Retry\\RetryStrategyInterface", &[]),
    (
        "Stamp\\NonSendableStampInterface",
        &["Stamp\\StampInterface"],
    ),
    (
        "Stamp\\PropagatedStampInterface",
        &["Stamp\\StampInterface"],
    ),
    (
        "Stamp\\SenderStampInterface",
        &["Stamp\\NonSendableStampInterface"],
    ),
    ("Stamp\\StampInterface", &[]),
    ("Transport\\CloseableTransportInterface", &[]),
    (
        "Transport\\Receiver\\ConnectionKeepaliveReceiverInterface",
        &["Transport\\Receiver\\KeepaliveReceiverInterface"],
    ),
    (
        "Transport\\Receiver\\KeepaliveReceiverInterface",
        &["Transport\\Receiver\\ReceiverInterface"],
    ),
    (
        "Transport\\Receiver\\ListableReceiverInterface",
        &["Transport\\Receiver\\ReceiverInterface"],
    ),
    ("Transport\\Receiver\\MessageCountAwareInterface", &[]),
    (
        "Transport\\Receiver\\QueueReceiverInterface",
        &["Transport\\Receiver\\ReceiverInterface"],
    ),
    ("Transport\\Receiver\\ReceiverInterface", &[]),
    (
        "Transport\\Sender\\BatchSenderInterface",
        &["Transport\\Sender\\SenderInterface"],
    ),
    ("Transport\\Sender\\SenderInterface", &[]),
    ("Transport\\Sender\\SendersLocatorInterface", &[]),
    (
        "Transport\\Serialization\\MessageTypeAwareSerializerInterface",
        &[],
    ),
    ("Transport\\Serialization\\SerializerInterface", &[]),
    ("Transport\\Serialization\\StampHeaderMapperInterface", &[]),
    ("Transport\\SetupableTransportInterface", &[]),
    ("Transport\\TransportFactoryInterface", &[]),
    (
        "Transport\\TransportInterface",
        &[
            "Transport\\Receiver\\ReceiverInterface",
            "Transport\\Sender\\SenderInterface",
        ],
    ),
];

/// Declares the interfaces that `registry` does not know.
fn register_interfaces(registry: &mut ClassRegistry) {
    let class = |name: &str| format!("Symfony\\Component\\Messenger\\{name}");
    for (name, parents) in INTERFACES {
        let name = class(name);
        if registry.class(&name).is_none() {
            let parents: Vec<String> = parents.iter().map(|parent| class(parent)).collect();
            let parents: Vec<&str> = parents.iter().map(String::as_str).collect();
            registry.add_class(ClassMetadata::interface(&name).with_interfaces(&parents));
        }
    }
}

/// Declares `__invoke($message)` of the handler class `class` to
/// `registry`: `MessengerPass` reads the message class `message` from the
/// type of the parameter.
pub fn declare_handler(registry: &mut ClassRegistry, class: &str, message: &str) {
    let Some(handler) = registry.class(class) else {
        return;
    };
    if registry.find_method(&handler, "__invoke").is_some() {
        return;
    }
    if registry.class(message).is_none() {
        registry.add_class(ClassMetadata::class(message));
    }
    let invoke = MethodMetadata::public("__invoke")
        .with_parameters(vec![ParameterMetadata::new("message", Some(message))]);
    registry.add_class((*handler).clone().with_method(invoke));
}

/// Declares the constructors to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    register_interfaces(registry);
    add(
        registry,
        MULTIPLIER_RETRY_STRATEGY,
        new_multiplier_retry_strategy,
    );
    add(
        registry,
        MultiplierCooldownStrategy::CLASS,
        new_multiplier_cooldown_strategy,
    );
    add(registry, OutboxSender::CLASS, new_outbox_sender);
    add(registry, InteropSerializer::CLASS, new_interop_serializer);
    add(registry, IdentityStampHeaderMapper::CLASS, |_| {
        Ok(stamp_header_mapper_value(
            IdentityStampHeaderMapper::CLASS,
            Arc::new(IdentityStampHeaderMapper),
        ))
    });
    add(
        registry,
        ClaimCheckSerializer::CLASS,
        new_claim_check_serializer,
    );
    add(registry, FailedMessageRepository::CLASS, |a| {
        Ok(new_failed_message_repository(a))
    });
    if registry.class(RedispatchMessage::CLASS).is_none() {
        registry.add_class(ClassMetadata::class(RedispatchMessage::CLASS));
    }
    add(
        registry,
        RedispatchMessageHandler::CLASS,
        new_redispatch_message_handler,
    );
    declare_handler(
        registry,
        RedispatchMessageHandler::CLASS,
        RedispatchMessage::CLASS,
    );
}
