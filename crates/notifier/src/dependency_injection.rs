//! The compiler pass of `NotifierBundle` and its run-time services for a
//! container's class registry (feature `dependency-injection`): the
//! notifier, its channels and policy, `Chatter`, `Texter`, the `Transport`
//! factories, the messenger handlers, the listeners, the admin recipients
//! and (feature `data-collector`) the `notifier.data_collector` collector.
//! The factories of the bridges come from their own `register_classes()`.
//!
//! `fromStrings()` gives transports that are made at their first use: the
//! container cannot give the factories of its iterator while it makes the
//! `chatter.transports` or `texter.transports` service.
//!
//! Upstream: none

mod remove_missing_dependencies_pass;

use std::fmt;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
pub use remove_missing_dependencies_pass::RemoveMissingDependenciesPass;
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::bundle_support::service::{Service, add_interfaces};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::Subscription;
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, callable_of, declare_subscriber, dispatcher_of,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::dependency_injection::services::HttpClientObject;
use symfony_http_foundation::request_stack_object::{CLASS as REQUEST_STACK, RequestStackObject};
use symfony_mailer::dependency_injection::transport_of as mailer_transport_of;
use symfony_mailer::messenger::SendEmailMessage;
use symfony_mailer::shared::{EnvelopeRef, SharedMessage as MailerMessage};
use symfony_messenger::MessageBusInterface;
use symfony_messenger::dependency_injection::services::{HandlerObject, bus_of, declare_handler};
use symfony_messenger::event::WorkerMessageFailedEvent;

use crate::bus::{MessengerBus, SharedBus, message_of};
use crate::channel::browser_channel::BrowserChannel;
use crate::channel::email_channel::{EmailBus, EmailChannel};
use crate::channel::{ChannelPolicy, ChannelPolicyInterface, Kind, MessageChannel, SharedChannel};
use crate::chatter::Chatter;
use crate::event::MessageEvent;
use crate::event_listener::notification_logger_listener::Disabled;
use crate::event_listener::{NotificationLoggerListener, SendFailedMessageToNotifierListener};
use crate::exception::Error as NotifierError;
use crate::flash_message::{FlashMessageImportanceMapperInterface, ImportanceMapper};
use crate::message::{MessageInterface, SentMessage, SharedMessage};
use crate::messenger::MessageHandler;
use crate::notifier::{
    ADMIN_RECIPIENTS_PROVIDER_INTERFACE, ChannelLocator, Channels, Notifier, NotifierInterface,
};
use crate::recipient::{Recipient, SharedRecipient};
use crate::transport::{
    NullTransportFactory, SharedHttpClient, SharedTransport, TransportFactoryInterface,
    TransportInterface, Transports,
};
use crate::transport_factory::{SharedFactory, Transport};

/// `Notifier::class`.
const NOTIFIER: &str = Notifier::CLASS;
/// `NotifierInterface::class`.
pub const NOTIFIER_INTERFACE: &str = "Symfony\\Component\\Notifier\\NotifierInterface";
/// `TransportInterface::class`.
const TRANSPORT_INTERFACE: &str = "Symfony\\Component\\Notifier\\Transport\\TransportInterface";
/// `TransportFactoryInterface::class`.
pub const TRANSPORT_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Notifier\\Transport\\TransportFactoryInterface";
/// `ChannelInterface::class`.
const CHANNEL_INTERFACE: &str = "Symfony\\Component\\Notifier\\Channel\\ChannelInterface";
/// `ChannelPolicyInterface::class`.
const CHANNEL_POLICY_INTERFACE: &str =
    "Symfony\\Component\\Notifier\\Channel\\ChannelPolicyInterface";
/// `ChatterInterface::class`.
pub const CHATTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\ChatterInterface";
/// `TexterInterface::class`.
pub const TEXTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\TexterInterface";
/// `FlashMessageImportanceMapperInterface::class`.
const FLASH_MESSAGE_IMPORTANCE_MAPPER_INTERFACE: &str =
    "Symfony\\Component\\Notifier\\FlashMessage\\FlashMessageImportanceMapperInterface";
/// `AbstractTransportFactory::class`.
const ABSTRACT_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Notifier\\Transport\\AbstractTransportFactory";
/// `EventSubscriberInterface::class`.
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";
/// `RecipientInterface::class` and the interfaces of `Recipient`.
const RECIPIENT_INTERFACES: [&str; 3] = [
    "Symfony\\Component\\Notifier\\Recipient\\RecipientInterface",
    "Symfony\\Component\\Notifier\\Recipient\\EmailRecipientInterface",
    "Symfony\\Component\\Notifier\\Recipient\\SmsRecipientInterface",
];
/// `Symfony\Contracts\Service\ResetInterface`.
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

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

/// A notifier exception as the container throws it.
fn thrown(error: &NotifierError) -> Thrown {
    Thrown::new(error.class_name(), error.message(), 0)
}

/// A container error of a notifier exception.
fn container_error(error: &NotifierError) -> Error {
    Error::new(
        ErrorKind::Other(error.class_name()),
        error.message().to_owned(),
    )
}

/// A PHP string's text.
fn text(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

/// `$class === $a || $class === $b ...`, case-insensitive, without a
/// leading backslash.
fn is_one_of(class: &str, classes: &[&str]) -> bool {
    let class = class.trim_start_matches('\\');
    classes.iter().any(|c| class.eq_ignore_ascii_case(c))
}

/// A transport service (also `Chatter` and `Texter`).
pub struct TransportObject {
    class: &'static str,
    interfaces: &'static [&'static str],
    transport: SharedTransport,
}

impl fmt::Debug for TransportObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TransportObject").field(&self.class).finish()
    }
}

impl TransportObject {
    /// The transport `transport` of the class `class`, as a PHP value.
    pub fn value(class: &'static str, transport: SharedTransport) -> Value {
        Self::with_interfaces(class, &[], transport)
    }

    fn with_interfaces(
        class: &'static str,
        interfaces: &'static [&'static str],
        transport: SharedTransport,
    ) -> Value {
        Value::new_object(Self {
            class,
            interfaces,
            transport,
        })
    }
}

impl PhpObject for TransportObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[self.class, TRANSPORT_INTERFACE]) || is_one_of(class, self.interfaces)
    }

    fn to_php_string(&self) -> Option<php2rs_compatibility_tools::value::PhpString> {
        Some(self.transport.to_string().into())
    }
}

/// The transport a PHP value holds, if it is a transport service.
pub fn transport_of(value: &Value) -> Option<SharedTransport> {
    let object = value.as_object()?.downcast_ref::<TransportObject>()?;
    Some(Arc::clone(&object.transport))
}

/// A transport factory service.
struct TransportFactoryObject {
    class: &'static str,
    factory: SharedFactory,
}

impl fmt::Debug for TransportFactoryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TransportFactoryObject")
            .field(&self.class)
            .finish()
    }
}

impl PhpObject for TransportFactoryObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[self.class, TRANSPORT_FACTORY_INTERFACE])
    }
}

/// The transport factory a PHP value holds, if it is one.
fn transport_factory_of(value: &Value) -> Option<SharedFactory> {
    let object = value
        .as_object()?
        .downcast_ref::<TransportFactoryObject>()?;
    Some(Arc::clone(&object.factory))
}

/// The event dispatcher argument at `position`, `None` when it is not one.
pub fn dispatcher_argument(
    arguments: &PhpArray,
    position: i64,
) -> Option<Arc<dyn EventDispatcherInterface>> {
    dispatcher_of(&argument(arguments, position, "dispatcher"))
}

/// The HTTP client argument at `position`, `None` when it is not one.
pub fn client_argument(arguments: &PhpArray, position: i64) -> Option<SharedHttpClient> {
    HttpClientObject::of(&argument(arguments, position, "client"))
        .map(|client| Arc::new(client) as SharedHttpClient)
}

/// A transport factory of the class `class`, as a PHP value: what an
/// application's own factory service gives.
pub fn transport_factory_value(class: &'static str, factory: SharedFactory) -> Value {
    Value::new_object(TransportFactoryObject { class, factory })
}

/// Declares to `registry` the transport factory `class`, a child class of
/// `AbstractTransportFactory` with its constructor, that `make` calls.
pub fn add_transport_factory<F: TransportFactoryInterface>(
    registry: &mut ClassRegistry,
    class: &'static str,
    make: fn(Option<Arc<dyn EventDispatcherInterface>>, Option<SharedHttpClient>) -> F,
) {
    add_transport_factory_with(registry, class, move |arguments| {
        Arc::new(make(
            dispatcher_argument(arguments, 0),
            client_argument(arguments, 1),
        ))
    });
}

/// Declares to `registry` the transport factory `class`, whose constructor
/// `make` is.
pub fn add_transport_factory_with(
    registry: &mut ClassRegistry,
    class: &'static str,
    make: impl Fn(&PhpArray) -> SharedFactory + Send + Sync + 'static,
) {
    add(registry, class, &[TRANSPORT_FACTORY_INTERFACE], move |a| {
        Ok(transport_factory_value(class, make(a)))
    });
}

/// The factories of a `Transport` service: an array, or the container's
/// iterator, walked when a transport is made.
type Factories = Arc<dyn Fn() -> Vec<SharedFactory> + Send + Sync>;

/// The `Transport` service: `fromStrings()` and `fromString()`.
struct TransportBuilderObject(Factories);

impl fmt::Debug for TransportBuilderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TransportBuilderObject")
    }
}

impl PhpObject for TransportBuilderObject {
    fn class(&self) -> &str {
        Transport::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["fromStrings".to_owned(), "fromString".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let given = arguments.first().cloned().unwrap_or_default();
        if name.eq_ignore_ascii_case("fromStrings") {
            let Some(array) = given.as_array() else {
                return Some(Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::fromStrings(): Argument #1 ($dsns) must be of type array, {} given",
                        Transport::CLASS,
                        given.debug_type()
                    ),
                    0,
                )));
            };
            let dsns = array
                .iter()
                .map(|(key, dsn)| {
                    (
                        String::from_utf8_lossy(&key.bytes()).into_owned(),
                        text(dsn).unwrap_or_default(),
                    )
                })
                .collect();
            return Some(Ok(TransportObject::value(
                Transports::CLASS,
                Arc::new(LazyTransports {
                    factories: Arc::clone(&self.0),
                    dsns,
                    made: OnceLock::new(),
                }),
            )));
        }
        if name.eq_ignore_ascii_case("fromString") {
            let dsn = text(&given).unwrap_or_default();
            return Some(
                Transport::new((self.0)())
                    .from_string(&dsn)
                    .map(|transport| TransportObject::value(Transport::CLASS, transport))
                    .map_err(|e| thrown(&e)),
            );
        }
        None
    }
}

/// The `Transports` of `fromStrings($dsns)`, made at their first use.
struct LazyTransports {
    factories: Factories,
    dsns: Vec<(String, String)>,
    made: OnceLock<crate::Result<Transports>>,
}

impl LazyTransports {
    fn transports(&self) -> &crate::Result<Transports> {
        self.made
            .get_or_init(|| Transport::new((self.factories)()).from_strings(&self.dsns))
    }
}

impl TransportInterface for LazyTransports {
    fn send(&self, message: &SharedMessage) -> crate::Result<Option<SentMessage>> {
        match self.transports() {
            Ok(transports) => transports.send(message),
            Err(error) => Err(error.clone()),
        }
    }

    fn supports(&self, message: &dyn MessageInterface) -> bool {
        self.transports()
            .as_ref()
            .is_ok_and(|transports| transports.supports(message))
    }

    fn to_string(&self) -> String {
        // `Transports::__toString()`: the names, which the DSNs give.
        let names: Vec<&str> = self.dsns.iter().map(|(name, _)| name.as_str()).collect();
        format!("[{}]", names.join(","))
    }
}

/// `new Transport($factories)`.
fn new_transport(arguments: &PhpArray) -> Result<Value> {
    let factories = argument(arguments, 0, "factories");
    let made: Factories =
        if symfony_dependency_injection::object::downcast::<RewindableGenerator>(&factories)
            .is_some()
        {
            Arc::new(move || {
                symfony_dependency_injection::object::downcast::<RewindableGenerator>(&factories)
                    .map_or_else(Vec::new, |generator| {
                        generator
                            .get_iterator()
                            .filter_map(std::result::Result::ok)
                            .filter_map(|(_, factory)| transport_factory_of(&factory))
                            .collect()
                    })
            })
        } else if let Some(array) = factories.as_array() {
            let list: Vec<SharedFactory> =
                array.values().filter_map(transport_factory_of).collect();
            Arc::new(move || list.clone())
        } else {
            return Err(type_error(
                &format!("{}::__construct", Transport::CLASS),
                1,
                "factories",
                "iterable",
                &factories,
            ));
        };
    Ok(Value::new_object(TransportBuilderObject(made)))
}

/// The messenger bus argument of a channel, `Chatter` or `Texter`.
fn message_bus_argument(
    method: &str,
    arguments: &PhpArray,
) -> Result<Option<Arc<dyn MessageBusInterface>>> {
    let value = argument(arguments, 1, "bus");
    if value.is_null() {
        return Ok(None);
    }
    let bus = bus_of(&value).ok_or_else(|| {
        type_error(
            method,
            2,
            "bus",
            "?Symfony\\Component\\Messenger\\MessageBusInterface",
            &value,
        )
    })?;
    Ok(Some(bus))
}

/// The bus argument of a channel, `Chatter` or `Texter`: `null` or a
/// messenger bus.
fn bus_argument(method: &str, arguments: &PhpArray) -> Result<Option<SharedBus>> {
    let bus = message_bus_argument(method, arguments)?;
    Ok(bus.map(|bus| Arc::new(MessengerBus(bus)) as SharedBus))
}

/// The transport argument of a channel, `Chatter` or `Texter`.
fn transport_argument(
    method: &str,
    arguments: &PhpArray,
    nullable: bool,
) -> Result<Option<SharedTransport>> {
    let value = argument(arguments, 0, "transport");
    if nullable && value.is_null() {
        return Ok(None);
    }
    transport_of(&value).map(Some).ok_or_else(|| {
        type_error(
            method,
            1,
            "transport",
            if nullable {
                "?Symfony\\Component\\Notifier\\Transport\\TransportInterface"
            } else {
                TRANSPORT_INTERFACE
            },
            &value,
        )
    })
}

/// `new Chatter($transport, $bus, $dispatcher)` and `new Texter(...)`.
fn new_chatter(arguments: &PhpArray, texter: bool) -> Result<Value> {
    let (class, interface): (&'static str, &'static [&'static str]) = if texter {
        (Chatter::TEXTER_CLASS, &[TEXTER_INTERFACE])
    } else {
        (Chatter::CLASS, &[CHATTER_INTERFACE])
    };
    let method = format!("{class}::__construct");
    let transport = transport_argument(&method, arguments, false)?
        .ok_or_else(|| Error::new(ErrorKind::Other("TypeError".to_owned()), method.clone()))?;
    let bus = bus_argument(&method, arguments)?;
    let dispatcher = dispatcher_of(&argument(arguments, 2, "dispatcher"));
    let chatter = if texter {
        Chatter::texter(transport, bus, dispatcher)
    } else {
        Chatter::new(transport, bus, dispatcher)
    };
    Ok(TransportObject::with_interfaces(
        class,
        interface,
        Arc::new(chatter),
    ))
}

/// A channel service.
pub struct ChannelObject {
    class: &'static str,
    channel: SharedChannel,
}

impl fmt::Debug for ChannelObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ChannelObject").field(&self.class).finish()
    }
}

impl PhpObject for ChannelObject {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[self.class, CHANNEL_INTERFACE])
    }
}

/// The channel a PHP value holds, if it is a channel service.
pub fn channel_of(value: &Value) -> Option<SharedChannel> {
    let object = value.as_object()?.downcast_ref::<ChannelObject>()?;
    Some(Arc::clone(&object.channel))
}

/// `new ChatChannel($transport, $bus)` (and the SMS, push and desktop
/// channels).
fn new_message_channel(kind: Kind, arguments: &PhpArray) -> Result<Value> {
    let method = format!("{}::__construct", kind.class());
    let transport = transport_argument(&method, arguments, true)?;
    let bus = bus_argument(&method, arguments)?;
    let channel = MessageChannel::new(kind, transport, bus).map_err(|e| container_error(&e))?;
    Ok(Value::new_object(ChannelObject {
        class: kind.class(),
        channel: Arc::new(channel),
    }))
}

/// The messenger bus of the email channel.
struct EmailMessengerBus(Arc<dyn MessageBusInterface>);

impl EmailBus for EmailMessengerBus {
    fn dispatch(
        &self,
        message: &MailerMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> crate::Result<()> {
        let send = SendEmailMessage::new(message.clone(), envelope.cloned());
        self.0
            .dispatch(Arc::new(send), Vec::new())
            .map(drop)
            .map_err(|e| {
                NotifierError::from_throwable(Box::new(
                    symfony_messenger::exception::ThrowableError(e),
                ))
            })
    }
}

/// `new EmailChannel($transport, $bus, $from)`; the envelope is not a
/// service of the bundle.
fn new_email_channel(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{}::__construct", EmailChannel::CLASS);
    let transport_value = argument(arguments, 0, "transport");
    let transport = if transport_value.is_null() {
        None
    } else {
        let transport = mailer_transport_of(&transport_value).ok_or_else(|| {
            type_error(
                &method,
                1,
                "transport",
                "?Symfony\\Component\\Mailer\\Transport\\TransportInterface",
                &transport_value,
            )
        })?;
        Some(transport)
    };
    let bus = message_bus_argument(&method, arguments)?
        .map(|bus| Arc::new(EmailMessengerBus(bus)) as Arc<dyn EmailBus>);
    let from = text(&argument(arguments, 2, "from"));
    let channel = EmailChannel::new(transport, bus, from.as_deref(), None)
        .map_err(|e| container_error(&e))?;
    Ok(Value::new_object(ChannelObject {
        class: EmailChannel::CLASS,
        channel: Arc::new(channel),
    }))
}

/// A mapper of the class `class` as a PHP value: what an application's own
/// mapper service gives.
pub fn flash_message_importance_mapper_value(
    class: &str,
    mapper: Arc<dyn FlashMessageImportanceMapperInterface>,
) -> Value {
    Service::new(class, mapper)
        .implementing(&[FLASH_MESSAGE_IMPORTANCE_MAPPER_INTERFACE])
        .into_value()
}

/// `new BrowserChannel($stack, $mapper)`.
fn new_browser_channel(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{}::__construct", BrowserChannel::CLASS);
    let stack_value = argument(arguments, 0, "stack");
    let stack = RequestStackObject::stack(&stack_value)
        .ok_or_else(|| type_error(&method, 1, "stack", REQUEST_STACK, &stack_value))?;
    let mapper_value = argument(arguments, 1, "mapper");
    let mapper = if mapper_value.is_null() {
        None
    } else {
        let mapper =
            Service::<Arc<dyn FlashMessageImportanceMapperInterface>>::of(&mapper_value).cloned();
        Some(mapper.ok_or_else(|| {
            type_error(
                &method,
                2,
                "mapper",
                FLASH_MESSAGE_IMPORTANCE_MAPPER_INTERFACE,
                &mapper_value,
            )
        })?)
    };
    Ok(Value::new_object(ChannelObject {
        class: BrowserChannel::CLASS,
        channel: Arc::new(BrowserChannel::new(stack, mapper)),
    }))
}

/// The channel policy service.
struct ChannelPolicyObject(Arc<ChannelPolicy>);

impl fmt::Debug for ChannelPolicyObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl PhpObject for ChannelPolicyObject {
    fn class(&self) -> &str {
        ChannelPolicy::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[ChannelPolicy::CLASS, CHANNEL_POLICY_INTERFACE])
    }
}

/// `new ChannelPolicy($policy)`: importances to lists of channels.
fn new_channel_policy(arguments: &PhpArray) -> Result<Value> {
    let value = argument(arguments, 0, "policy");
    let Some(array) = value.as_array() else {
        return Err(type_error(
            &format!("{}::__construct", ChannelPolicy::CLASS),
            1,
            "policy",
            "array",
            &value,
        ));
    };
    let policy = array
        .iter()
        .map(|(importance, channels)| {
            (
                String::from_utf8_lossy(&importance.bytes()).into_owned(),
                channels
                    .as_array()
                    .map_or_else(Vec::new, |list| list.values().filter_map(text).collect()),
            )
        })
        .collect();
    Ok(Value::new_object(ChannelPolicyObject(Arc::new(
        ChannelPolicy::new(policy),
    ))))
}

/// A recipient service (`notifier.admin_recipient.*`).
struct RecipientObject(Arc<Recipient>);

impl fmt::Debug for RecipientObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl PhpObject for RecipientObject {
    fn class(&self) -> &str {
        Recipient::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[Recipient::CLASS]) || is_one_of(class, &RECIPIENT_INTERFACES)
    }
}

/// `new Recipient($email, $phone)`.
fn new_recipient(arguments: &PhpArray) -> Result<Value> {
    let email = text(&argument(arguments, 0, "email")).unwrap_or_default();
    let phone = text(&argument(arguments, 1, "phone")).unwrap_or_default();
    let recipient = Recipient::new(&email, &phone).map_err(|e| container_error(&e))?;
    Ok(Value::new_object(RecipientObject(Arc::new(recipient))))
}

/// The channels of a service locator argument.
struct LocatorChannels(Value);

impl ChannelLocator for LocatorChannels {
    fn has(&self, name: &str) -> bool {
        symfony_dependency_injection::object::downcast::<ServiceLocator>(&self.0)
            .is_some_and(|locator| locator.has(name))
    }

    fn get(&self, name: &str) -> crate::Result<SharedChannel> {
        let locator = symfony_dependency_injection::object::downcast::<ServiceLocator>(&self.0)
            .ok_or_else(|| NotifierError::logic("The channels are not a service locator."))?;
        let value = locator
            .get(name)
            .map_err(|e| NotifierError::from_throwable(Box::new(e)))?;
        channel_of(&value).ok_or_else(|| {
            NotifierError::logic(format!("The \"{name}\" service is not a notifier channel."))
        })
    }
}

/// A notifier service, with `addAdminRecipient()`.
pub struct NotifierObject(Arc<Notifier>);

impl fmt::Debug for NotifierObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NotifierObject")
    }
}

impl PhpObject for NotifierObject {
    fn class(&self) -> &str {
        NOTIFIER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(
            class,
            &[
                NOTIFIER,
                NOTIFIER_INTERFACE,
                ADMIN_RECIPIENTS_PROVIDER_INTERFACE,
            ],
        )
    }

    fn methods(&self) -> Vec<String> {
        vec!["addAdminRecipient".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("addAdminRecipient") {
            return None;
        }
        let given = arguments.first().cloned().unwrap_or_default();
        let Some(recipient) = given
            .as_object()
            .and_then(|o| o.downcast_ref::<RecipientObject>())
            .map(|r| Arc::clone(&r.0) as SharedRecipient)
        else {
            return Some(Err(Thrown::new(
                "TypeError",
                format!(
                    "{NOTIFIER}::addAdminRecipient(): Argument #1 ($recipient) must be of type {}, {} given",
                    RECIPIENT_INTERFACES[0],
                    given.debug_type()
                ),
                0,
            )));
        };
        self.0.add_admin_recipient(recipient);
        Some(Ok(Value::Null))
    }
}

/// The notifier a PHP value holds, if it is a notifier service.
pub fn notifier_of(value: &Value) -> Option<Arc<dyn NotifierInterface>> {
    let object = value.as_object()?.downcast_ref::<NotifierObject>()?;
    Some(Arc::clone(&object.0) as Arc<dyn NotifierInterface>)
}

/// `new Notifier($channels, $policy)`.
fn new_notifier(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{NOTIFIER}::__construct");
    let channels_value = argument(arguments, 0, "channels");
    let channels =
        if symfony_dependency_injection::object::downcast::<ServiceLocator>(&channels_value)
            .is_some()
        {
            Channels::Locator(Arc::new(LocatorChannels(channels_value)))
        } else if let Some(array) = channels_value.as_array() {
            Channels::Map(
                array
                    .iter()
                    .filter_map(|(name, channel)| {
                        Some((
                            String::from_utf8_lossy(&name.bytes()).into_owned(),
                            channel_of(channel)?,
                        ))
                    })
                    .collect(),
            )
        } else {
            return Err(type_error(
                &method,
                1,
                "channels",
                "Psr\\Container\\ContainerInterface|array",
                &channels_value,
            ));
        };
    let policy_value = argument(arguments, 1, "policy");
    let policy: Option<Arc<dyn ChannelPolicyInterface>> = if policy_value.is_null() {
        None
    } else {
        let policy = policy_value
            .as_object()
            .and_then(|o| o.downcast_ref::<ChannelPolicyObject>())
            .map(|p| Arc::clone(&p.0) as Arc<dyn ChannelPolicyInterface>)
            .ok_or_else(|| {
                type_error(
                    &method,
                    2,
                    "policy",
                    &format!("?{CHANNEL_POLICY_INTERFACE}"),
                    &policy_value,
                )
            })?;
        Some(policy)
    };
    Ok(Value::new_object(NotifierObject(Arc::new(Notifier::new(
        channels, policy,
    )))))
}

/// `new MessageHandler($transport)`: the handler the bus calls.
fn new_message_handler(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{}::__construct", MessageHandler::CLASS);
    let transport = transport_argument(&method, arguments, false)?
        .ok_or_else(|| Error::new(ErrorKind::Other("TypeError".to_owned()), method.clone()))?;
    let handler = MessageHandler::new(transport);
    Ok(HandlerObject::value(
        MessageHandler::CLASS,
        Arc::new(move |arguments: &[Value]| {
            let message = arguments
                .first()
                .and_then(Value::as_object)
                .and_then(message_of)
                .ok_or_else(|| {
                    symfony_messenger::exception::thrown(
                        "TypeError",
                        format!(
                            "{}::__invoke(): Argument #1 ($message) must be of type Symfony\\Component\\Notifier\\Message\\MessageInterface",
                            MessageHandler::CLASS
                        ),
                    )
                })?;
            // The handled result is `null`: a `SentMessage` is not a PHP
            // value here.
            handler.invoke(&message).map(|_| Value::Null).map_err(|e| {
                symfony_messenger::exception::thrown(&e.class_name(), e.message().to_owned())
            })
        }),
    ))
}

/// `new NotificationLoggerListener($disabled)`: with `reset()`
/// (`kernel.reset`).
fn new_notification_logger_listener(arguments: &PhpArray) -> Result<Value> {
    let disabled_value = argument(arguments, 0, "disabled");
    let disabled: Option<Disabled> = if disabled_value.is_null() {
        None
    } else {
        let Some(disabled) = Closure::from_value(&disabled_value).cloned() else {
            return Err(type_error(
                &format!("{}::__construct", NotificationLoggerListener::CLASS),
                1,
                "disabled",
                "?Closure",
                &disabled_value,
            ));
        };
        Some(Box::new(move || {
            disabled.invoke(&[]).is_ok_and(|v| v.is_truthy())
        }))
    };
    Ok(notification_logger_listener_value(Arc::new(
        NotificationLoggerListener::new(disabled),
    )))
}

/// The PHP object of `listener`, whose clone has its own events.
fn notification_logger_listener_value(listener: Arc<NotificationLoggerListener>) -> Value {
    let reset = Arc::clone(&listener);
    let copied = Arc::clone(&listener);
    CallableObject::subscriber(listener)
        .with_interfaces(&[RESET_INTERFACE])
        .with_methods(&["reset"], move |name, _| {
            name.eq_ignore_ascii_case("reset").then(|| {
                reset.reset();
                Ok(Value::Null)
            })
        })
        .with_clone(move || notification_logger_listener_value(Arc::new((*copied).clone())))
        .into_value()
}

/// The `NotificationLoggerListener` a PHP value holds, if it is one.
pub fn notification_logger_listener_of(value: &Value) -> Option<Arc<NotificationLoggerListener>> {
    let object = callable_of(value)?;
    let any: Arc<dyn std::any::Any + Send + Sync> = object;
    any.downcast::<NotificationLoggerListener>().ok()
}

/// `new SendFailedMessageToNotifierListener($notifier)`.
fn new_send_failed_message_to_notifier_listener(arguments: &PhpArray) -> Result<Value> {
    let value = argument(arguments, 0, "notifier");
    let notifier = notifier_of(&value).ok_or_else(|| {
        type_error(
            &format!(
                "{}::__construct",
                SendFailedMessageToNotifierListener::CLASS
            ),
            1,
            "notifier",
            NOTIFIER_INTERFACE,
            &value,
        )
    })?;
    Ok(
        CallableObject::subscriber(Arc::new(SendFailedMessageToNotifierListener::new(notifier)))
            .into_value(),
    )
}

/// Adds `class` to `registry` with `constructor`, keeping what the
/// registry knows of it.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    interfaces: &[&str],
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    add_interfaces(registry, interfaces);
    let metadata = registry
        .class(class)
        .map_or_else(
            || ClassMetadata::class(class).with_interfaces(interfaces),
            |c| (*c).clone(),
        )
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the classes and interfaces of the notifier
/// services, with their constructors.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(
        registry,
        NOTIFIER,
        &[NOTIFIER_INTERFACE, ADMIN_RECIPIENTS_PROVIDER_INTERFACE],
        new_notifier,
    );
    add(
        registry,
        ChannelPolicy::CLASS,
        &[CHANNEL_POLICY_INTERFACE],
        new_channel_policy,
    );
    for mapper in [ImportanceMapper::DEFAULT, ImportanceMapper::BOOTSTRAP] {
        add(
            registry,
            mapper.class(),
            &[FLASH_MESSAGE_IMPORTANCE_MAPPER_INTERFACE],
            move |_| {
                Ok(flash_message_importance_mapper_value(
                    mapper.class(),
                    Arc::new(mapper),
                ))
            },
        );
    }
    let channel = &[CHANNEL_INTERFACE];
    for kind in [Kind::Chat, Kind::Sms, Kind::Push, Kind::Desktop] {
        add(registry, kind.class(), channel, move |a| {
            new_message_channel(kind, a)
        });
    }
    add(
        registry,
        BrowserChannel::CLASS,
        channel,
        new_browser_channel,
    );
    add(registry, EmailChannel::CLASS, channel, new_email_channel);
    add(
        registry,
        Chatter::CLASS,
        &[CHATTER_INTERFACE, TRANSPORT_INTERFACE],
        |a| new_chatter(a, false),
    );
    add(
        registry,
        Chatter::TEXTER_CLASS,
        &[TEXTER_INTERFACE, TRANSPORT_INTERFACE],
        |a| new_chatter(a, true),
    );
    if registry.class(Transports::CLASS).is_none() {
        registry.add_class(
            ClassMetadata::class(Transports::CLASS).with_interfaces(&[TRANSPORT_INTERFACE]),
        );
    }
    add(registry, Transport::CLASS, &[], new_transport);
    add_interfaces(registry, &[TRANSPORT_FACTORY_INTERFACE]);
    if registry.class(ABSTRACT_TRANSPORT_FACTORY).is_none() {
        registry.add_class(
            ClassMetadata::class(ABSTRACT_TRANSPORT_FACTORY)
                .with_abstract(true)
                .with_interfaces(&[TRANSPORT_FACTORY_INTERFACE]),
        );
    }
    add_transport_factory_with(registry, NullTransportFactory::CLASS, |a| {
        Arc::new(NullTransportFactory::new(dispatcher_argument(a, 0)))
    });
    add(registry, MessageHandler::CLASS, &[], new_message_handler);
    declare_handler(
        registry,
        MessageHandler::CLASS,
        "Symfony\\Component\\Notifier\\Message\\MessageInterface",
    );
    add(
        registry,
        Recipient::CLASS,
        &RECIPIENT_INTERFACES,
        new_recipient,
    );
    register_listeners(registry);
    #[cfg(feature = "data-collector")]
    collector::register_classes(registry);
}

/// The listeners.
fn register_listeners(registry: &mut ClassRegistry) {
    declare_subscriber(
        registry,
        NotificationLoggerListener::CLASS,
        [(
            MessageEvent::CLASS,
            Subscription::Prioritized("onNotification", -255),
        )],
    );
    declare_subscriber(
        registry,
        SendFailedMessageToNotifierListener::CLASS,
        [(
            WorkerMessageFailedEvent::CLASS,
            Subscription::Method("onMessageFailed"),
        )],
    );
    add(
        registry,
        NotificationLoggerListener::CLASS,
        &[EVENT_SUBSCRIBER_INTERFACE, RESET_INTERFACE],
        new_notification_logger_listener,
    );
    add(
        registry,
        SendFailedMessageToNotifierListener::CLASS,
        &[EVENT_SUBSCRIBER_INTERFACE],
        new_send_failed_message_to_notifier_listener,
    );
}

/// The `notifier.data_collector` service (feature `data-collector`).
#[cfg(feature = "data-collector")]
mod collector {
    use std::sync::Arc;

    use php2rs_compatibility_tools::value::{PhpArray, Value};
    use symfony_dependency_injection::class_metadata::ClassRegistry;
    use symfony_dependency_injection::exception::Result;
    use symfony_http_kernel::profiler::collector::collector;
    use symfony_http_kernel::profiler::services::{
        COLLECTOR, collector_value, register_collector_class,
    };

    use super::{add, argument, notification_logger_listener_of, type_error};
    use crate::data_collector::NotificationDataCollector;
    use crate::event_listener::NotificationLoggerListener;

    /// `new NotificationDataCollector($logger)`.
    fn new_notification_data_collector(arguments: &PhpArray) -> Result<Value> {
        let logger_value = argument(arguments, 0, "logger");
        let logger = notification_logger_listener_of(&logger_value).ok_or_else(|| {
            type_error(
                &format!("{}::__construct", NotificationDataCollector::CLASS),
                1,
                "logger",
                NotificationLoggerListener::CLASS,
                &logger_value,
            )
        })?;
        Ok(collector_value(
            NotificationDataCollector::CLASS,
            collector(Box::new(NotificationDataCollector::new(logger))),
            COLLECTOR,
            Vec::new(),
            None,
        ))
    }

    /// Declares the collector's constructor, and its class to the
    /// profiler storages.
    pub(super) fn register_classes(registry: &mut ClassRegistry) {
        register_collector_class(
            NotificationDataCollector::CLASS,
            Arc::new(|data| Box::new(NotificationDataCollector::from_serialized(data))),
        );
        add(
            registry,
            NotificationDataCollector::CLASS,
            &[],
            new_notification_data_collector,
        );
    }
}
