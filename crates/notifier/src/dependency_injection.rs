//! The run-time services of `FrameworkBundle`'s `notifier.php` and
//! `notifier_transports.php` for a container's class registry (feature
//! `dependency-injection`): the notifier, its channels and policy,
//! `Chatter`, `Texter`, the `Transport` factories, the messenger handlers,
//! the listeners, the admin recipients and (feature `data-collector`) the
//! `notifier.data_collector` collector.
//!
//! `fromStrings()` gives transports that are made at their first use: the
//! container cannot give the factories of its iterator while it makes the
//! `chatter.transports` or `texter.transports` service.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, OnceLock};

use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::{CallableObject, callable_of, dispatcher_of};
use symfony_messenger::dependency_injection::services::{HandlerObject, bus_of};

use crate::bus::{MessengerBus, SharedBus, message_of};
use crate::channel::{ChannelPolicy, ChannelPolicyInterface, Kind, MessageChannel, SharedChannel};
use crate::chatter::Chatter;
use crate::event_listener::{NotificationLoggerListener, SendFailedMessageToNotifierListener};
use crate::exception::Error as NotifierError;
use crate::message::{MessageInterface, SentMessage, SharedMessage};
use crate::messenger::MessageHandler;
use crate::notifier::{ChannelLocator, Channels, Notifier, NotifierInterface};
use crate::recipient::{Recipient, SharedRecipient};
use crate::transport::{NullTransportFactory, SharedTransport, TransportInterface, Transports};
use crate::transport_factory::{SharedFactory, Transport};

/// `Notifier::class`.
const NOTIFIER: &str = Notifier::CLASS;
/// `NotifierInterface::class`.
pub const NOTIFIER_INTERFACE: &str = "Symfony\\Component\\Notifier\\NotifierInterface";
/// `TransportInterface::class`.
const TRANSPORT_INTERFACE: &str = "Symfony\\Component\\Notifier\\Transport\\TransportInterface";
/// `TransportFactoryInterface::class`.
const TRANSPORT_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Notifier\\Transport\\TransportFactoryInterface";
/// `ChannelInterface::class`.
const CHANNEL_INTERFACE: &str = "Symfony\\Component\\Notifier\\Channel\\ChannelInterface";
/// `ChannelPolicyInterface::class`.
const CHANNEL_POLICY_INTERFACE: &str =
    "Symfony\\Component\\Notifier\\Channel\\ChannelPolicyInterface";
/// `ChatterInterface::class`.
const CHATTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\ChatterInterface";
/// `TexterInterface::class`.
const TEXTER_INTERFACE: &str = "Symfony\\Component\\Notifier\\TexterInterface";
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

    fn to_php_string(&self) -> Option<php_value::PhpString> {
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

/// `new NullTransportFactory($dispatcher, $client)`.
fn new_null_transport_factory(arguments: &PhpArray) -> Value {
    Value::new_object(TransportFactoryObject {
        class: NullTransportFactory::CLASS,
        factory: Arc::new(NullTransportFactory::new(dispatcher_of(&argument(
            arguments,
            0,
            "dispatcher",
        )))),
    })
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

/// The bus argument of a channel, `Chatter` or `Texter`: `null` or a
/// messenger bus.
fn bus_argument(method: &str, arguments: &PhpArray) -> Result<Option<SharedBus>> {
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
    Ok(Some(Arc::new(MessengerBus(bus))))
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
        is_one_of(class, &[NOTIFIER, NOTIFIER_INTERFACE])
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

/// `new NotificationLoggerListener()`: with `reset()` (`kernel.reset`).
fn new_notification_logger_listener() -> Value {
    let listener = Arc::new(NotificationLoggerListener::new(None));
    let reset = Arc::clone(&listener);
    CallableObject::subscriber(listener)
        .with_interfaces(&[RESET_INTERFACE])
        .with_methods(&["reset"], move |name, _| {
            name.eq_ignore_ascii_case("reset").then(|| {
                reset.reset();
                Ok(Value::Null)
            })
        })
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
fn add(registry: &mut ClassRegistry, class: &str, constructor: fn(&PhpArray) -> Result<Value>) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the constructors of the notifier services.
pub fn register_classes(registry: &mut ClassRegistry) {
    add(registry, NOTIFIER, new_notifier);
    add(registry, ChannelPolicy::CLASS, new_channel_policy);
    add(registry, Kind::Chat.class(), |a| {
        new_message_channel(Kind::Chat, a)
    });
    add(registry, Kind::Sms.class(), |a| {
        new_message_channel(Kind::Sms, a)
    });
    add(registry, Kind::Push.class(), |a| {
        new_message_channel(Kind::Push, a)
    });
    add(registry, Kind::Desktop.class(), |a| {
        new_message_channel(Kind::Desktop, a)
    });
    add(registry, Chatter::CLASS, |a| new_chatter(a, false));
    add(registry, Chatter::TEXTER_CLASS, |a| new_chatter(a, true));
    add(registry, Transport::CLASS, new_transport);
    add(registry, NullTransportFactory::CLASS, |a| {
        Ok(new_null_transport_factory(a))
    });
    add(registry, MessageHandler::CLASS, new_message_handler);
    add(registry, Recipient::CLASS, new_recipient);
    add(registry, NotificationLoggerListener::CLASS, |_| {
        Ok(new_notification_logger_listener())
    });
    add(
        registry,
        SendFailedMessageToNotifierListener::CLASS,
        new_send_failed_message_to_notifier_listener,
    );
    #[cfg(feature = "data-collector")]
    collector::register_classes(registry);
}

/// The `notifier.data_collector` service (feature `data-collector`).
#[cfg(feature = "data-collector")]
mod collector {
    use std::sync::Arc;

    use php_value::{PhpArray, Value};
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
            new_notification_data_collector,
        );
    }
}
