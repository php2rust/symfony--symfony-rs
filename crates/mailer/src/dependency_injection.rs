//! The compiler pass of `MailerBundle`, and the run-time services of its
//! `mailer.php`, `mailer_transports.php` and `mailer_debug.php` for a
//! container's class registry (feature `dependency-injection`): the
//! mailer, the `Transport` factory and the transport factories, the
//! messenger handler, the listeners, (feature `console`) the
//! `mailer:test` command and (feature `data-collector`) the
//! `mailer.data_collector` collector.
//!
//! A bridge declares its transport factory with
//! [`add_transport_factory`].
//!
//! `Transport` walks the container's `mailer.transport_factory` iterator
//! at each `fromString()`, as PHP walks its `iterable`: a factory is made
//! only when the ones before it do not support the DSN. `fromStrings()`
//! gives transports that are made at their first use: the container
//! cannot give the iterator's factories while it makes the
//! `mailer.transports` service.
//!
//! Upstream: none

#[cfg(feature = "pgp")]
mod pgp_services;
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
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::service_object::call_method;
use symfony_event_dispatcher::Subscription;
use symfony_event_dispatcher::dependency_injection::{
    CallableObject, callable_of, declare_subscriber, dispatcher_of,
};
use symfony_http_client::dependency_injection::services::HttpClientObject;
use symfony_messenger::dependency_injection::services::{HandlerObject, bus_of, declare_handler};
use symfony_mime::address::AddressArg;
use symfony_mime::dependency_injection::mailer_objects::{
    BODY_RENDERER_INTERFACE, BodyRendererObject, DKIM_SIGNER, DkimSignerObject, HEADERS,
    HeadersObject, SMimeSignerObject, header_value,
};
use symfony_rate_limiter::service_object::RateLimiterFactoryObject;

use crate::event::MessageEvent;
use crate::event_listener::dkim_signed_message_listener::DkimSignedMessageListener;
use crate::event_listener::envelope_listener::EnvelopeListener;
use crate::event_listener::in_memory_smime_certificate_repository::InMemorySmimeCertificateRepository;
use crate::event_listener::message_listener::MessageListener;
use crate::event_listener::message_logger_listener::{Disabled, MessageLoggerListener};
use crate::event_listener::messenger_transport_listener::MessengerTransportListener;
use crate::event_listener::smime_certificate_repository_interface::SmimeCertificateRepositoryInterface;
use crate::event_listener::smime_encrypted_message_listener::{
    OnMissingCertificate, SmimeEncryptedMessageListener,
};
use crate::event_listener::smime_signed_message_listener::SmimeSignedMessageListener;
use crate::exception::Error as MailerError;
use crate::header::TrackingHeader;
use crate::mailer::{Mailer, MailerInterface};
use crate::messenger::message_handler::MessageHandler;
use crate::transport::abstract_transport_factory::AbstractTransportFactory;
use crate::transport::native_transport_factory::NativeTransportFactory;
use crate::transport::null_transport_factory::NullTransportFactory;
use crate::transport::sendmail_transport_factory::SendmailTransportFactory;
use crate::transport::smtp::EsmtpTransportFactory;
use crate::transport::transport_factory_interface::{
    SharedTransportFactory, TransportFactoryInterface,
};
use crate::transport::transport_interface::{SharedTransport, TransportInterface};
use crate::transport::transports::Transports;
use crate::transport_factory::{RateLimiterLocator, Transport};
use crate::{EnvelopeRef, SentMessage, SharedMessage, objects};

/// `Mailer::class`.
pub const MAILER: &str = "Symfony\\Component\\Mailer\\Mailer";
/// `MailerInterface::class`.
pub const MAILER_INTERFACE: &str = "Symfony\\Component\\Mailer\\MailerInterface";
/// `Transport::class`.
pub const TRANSPORT: &str = "Symfony\\Component\\Mailer\\Transport";
/// `Transports::class`.
pub const TRANSPORTS: &str = "Symfony\\Component\\Mailer\\Transport\\Transports";
/// `TransportInterface::class`.
pub const TRANSPORT_INTERFACE: &str = "Symfony\\Component\\Mailer\\Transport\\TransportInterface";
/// `TransportFactoryInterface::class`.
const TRANSPORT_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\Mailer\\Transport\\TransportFactoryInterface";
/// `NullTransportFactory::class`.
pub const NULL_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Mailer\\Transport\\NullTransportFactory";
/// `EnvelopeListener::class`.
const ENVELOPE_LISTENER: &str = "Symfony\\Component\\Mailer\\EventListener\\EnvelopeListener";
/// `MessengerTransportListener::class`.
const MESSENGER_TRANSPORT_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\MessengerTransportListener";
/// `DkimSignedMessageListener::class`.
const DKIM_SIGNED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\DkimSignedMessageListener";
/// `SmimeSignedMessageListener::class`.
const SMIME_SIGNED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\SmimeSignedMessageListener";
/// `SmimeEncryptedMessageListener::class`.
const SMIME_ENCRYPTED_MESSAGE_LISTENER: &str =
    "Symfony\\Component\\Mailer\\EventListener\\SmimeEncryptedMessageListener";
/// `SmimeCertificateRepositoryInterface::class`.
const SMIME_CERTIFICATE_REPOSITORY_INTERFACE: &str =
    "Symfony\\Component\\Mailer\\EventListener\\SmimeCertificateRepositoryInterface";
/// `InMemorySmimeCertificateRepository::class`.
pub const IN_MEMORY_SMIME_CERTIFICATE_REPOSITORY: &str =
    "Symfony\\Component\\Mailer\\EventListener\\InMemorySmimeCertificateRepository";
/// `InMemoryPgpPublicKeyRepository::class`.
pub const IN_MEMORY_PGP_PUBLIC_KEY_REPOSITORY: &str =
    "Symfony\\Component\\Mailer\\EventListener\\InMemoryPgpPublicKeyRepository";
/// `Symfony\Contracts\Service\ResetInterface`.
const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

const ABSTRACT_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Mailer\\Transport\\AbstractTransportFactory";
const PGP_PUBLIC_KEY_REPOSITORY_INTERFACE: &str =
    "Symfony\\Component\\Mailer\\EventListener\\PgpPublicKeyRepositoryInterface";
const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";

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

/// A mailer exception as the container throws it.
fn thrown(error: &MailerError) -> Thrown {
    Thrown::new(error.class().name(), error.message(), 0)
}

/// A container error of a mailer exception.
fn container_error(error: &MailerError) -> Error {
    Error::new(
        ErrorKind::Other(error.class().name().to_owned()),
        error.message().to_owned(),
    )
}

/// A PHP string's text.
fn text(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

/// A transport service.
pub struct TransportObject {
    class: &'static str,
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
        Value::new_object(Self { class, transport })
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
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class) || class.eq_ignore_ascii_case(TRANSPORT_INTERFACE)
    }

    fn to_php_string(&self) -> Option<php2rs_compatibility_tools::value::PhpString> {
        Some(self.transport.to_string().into())
    }

    fn methods(&self) -> Vec<String> {
        if self.class == TRANSPORTS {
            vec!["close".to_owned()]
        } else {
            Vec::new()
        }
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Result<Value, Thrown>> {
        // `Transports::close()`, of the `kernel.reset` tag
        (self.class == TRANSPORTS && name.eq_ignore_ascii_case("close")).then(|| {
            self.transport
                .stop_connection()
                .map(|()| Value::Null)
                .map_err(|e| thrown(&e))
        })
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
    factory: SharedTransportFactory,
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
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || class.eq_ignore_ascii_case(TRANSPORT_FACTORY_INTERFACE)
    }
}

/// The transport factory a PHP value holds, if it is one.
fn transport_factory_of(value: &Value) -> Option<SharedTransportFactory> {
    let object = value
        .as_object()?
        .downcast_ref::<TransportFactoryObject>()?;
    Some(Arc::clone(&object.factory))
}

/// `__construct($dispatcher, $client, $logger)` of a transport factory.
fn factory_base(arguments: &PhpArray) -> AbstractTransportFactory {
    let mut base = AbstractTransportFactory::new(
        dispatcher_of(&argument(arguments, 0, "dispatcher")),
        logger_of(&argument(arguments, 2, "logger")),
    );
    base.client =
        HttpClientObject::of(&argument(arguments, 1, "client")).map(|client| Arc::new(client) as _);
    base
}

/// A transport factory of the class `class`, as a PHP value: what an
/// application's own factory service gives.
pub fn transport_factory_value(class: &'static str, factory: SharedTransportFactory) -> Value {
    Value::new_object(TransportFactoryObject { class, factory })
}

/// Declares to `registry` the transport factory `class`, a child class of
/// `AbstractTransportFactory` that `make` constructs from its arguments.
pub fn add_transport_factory<F: TransportFactoryInterface + 'static>(
    registry: &mut ClassRegistry,
    class: &'static str,
    make: fn(AbstractTransportFactory) -> F,
) {
    add_interfaces(registry, &[TRANSPORT_FACTORY_INTERFACE]);
    add(registry, class, &[TRANSPORT_FACTORY_INTERFACE], move |a| {
        Ok(transport_factory_value(
            class,
            Arc::new(make(factory_base(a))),
        ))
    });
}

/// The `Transport` service: `fromStrings()` and `fromString()`.
struct TransportBuilderObject(Transport);

impl fmt::Debug for TransportBuilderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TransportBuilderObject")
    }
}

impl PhpObject for TransportBuilderObject {
    fn class(&self) -> &str {
        TRANSPORT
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
                        "{TRANSPORT}::fromStrings(): Argument #1 ($dsns) must be of type array, {} given",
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
                TRANSPORTS,
                Arc::new(LazyTransports {
                    transport: self.0.clone(),
                    dsns,
                    made: OnceLock::new(),
                }),
            )));
        }
        if name.eq_ignore_ascii_case("fromString") {
            let dsn = text(&given).unwrap_or_default();
            return Some(
                self.0
                    .from_string(&dsn)
                    .map(|transport| TransportObject::value(TRANSPORT_INTERFACE, transport))
                    .map_err(|e| thrown(&e)),
            );
        }
        None
    }
}

/// The `Transports` of `fromStrings($dsns)`, made at their first use:
/// the container cannot give the factories of its iterator while it makes
/// the `mailer.transports` service, so an invalid DSN throws at the first
/// message instead of when the service is made.
struct LazyTransports {
    transport: Transport,
    dsns: Vec<(String, String)>,
    made: OnceLock<crate::Result<Transports>>,
}

impl LazyTransports {
    fn transports(&self) -> &crate::Result<Transports> {
        self.made
            .get_or_init(|| self.transport.from_strings(self.dsns.clone()))
    }
}

impl fmt::Display for LazyTransports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `Transports::__toString()`: the names, which the DSNs give.
        let names: Vec<&str> = self.dsns.iter().map(|(name, _)| name.as_str()).collect();
        write!(f, "[{}]", names.join(","))
    }
}

impl TransportInterface for LazyTransports {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> crate::Result<Option<SentMessage>> {
        match self.transports() {
            Ok(transports) => transports.send(message, envelope),
            Err(error) => Err(error.clone()),
        }
    }

    fn stop_connection(&self) -> crate::Result<()> {
        match self.made.get() {
            Some(Ok(transports)) => transports.close(),
            // no message was sent: no connection is open
            _ => Ok(()),
        }
    }
}

/// `$rateLimiterLocator`: the rate limiter factories of the locator
/// `value` by the name of their transport.
fn rate_limiters(value: Value) -> RateLimiterLocator {
    Arc::new(move |name| {
        let Some(locator) =
            symfony_dependency_injection::object::downcast::<ServiceLocator>(&value)
        else {
            return Ok(None);
        };
        if !locator.has(name) {
            return Ok(None);
        }
        let service = locator.get(name).map_err(|e| {
            symfony_mime::Error::foreign(
                vec![e.class(), "Exception".to_owned(), "Throwable".to_owned()],
                e.message(),
            )
        })?;
        Ok(RateLimiterFactoryObject::of(&service))
    })
}

/// `new Transport($factories, $rateLimiterLocator)`.
fn new_transport(arguments: &PhpArray) -> Result<Value> {
    let factories = argument(arguments, 0, "factories");
    let transport =
        if symfony_dependency_injection::object::downcast::<RewindableGenerator>(&factories)
            .is_some()
        {
            Transport::with_iterable(Arc::new(move || {
                let Some(generator) = symfony_dependency_injection::object::downcast::<
                    RewindableGenerator,
                >(&factories) else {
                    return Box::new(std::iter::empty());
                };
                Box::new(
                    generator
                        .get_iterator()
                        .filter_map(std::result::Result::ok)
                        .filter_map(|(_, factory)| transport_factory_of(&factory)),
                )
            }))
        } else if let Some(array) = factories.as_array() {
            Transport::new(array.values().filter_map(transport_factory_of).collect())
        } else {
            return Err(type_error(
                &format!("{TRANSPORT}::__construct"),
                1,
                "factories",
                "iterable",
                &factories,
            ));
        };
    let locator = argument(arguments, 1, "rateLimiterLocator");
    let transport = if locator.is_null() {
        transport
    } else {
        transport.with_rate_limiters(rate_limiters(locator))
    };
    Ok(Value::new_object(TransportBuilderObject(transport)))
}

/// A mailer service.
pub struct MailerObject(Arc<Mailer>);

impl fmt::Debug for MailerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MailerObject")
    }
}

impl PhpObject for MailerObject {
    fn class(&self) -> &str {
        MAILER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(MAILER) || class.eq_ignore_ascii_case(MAILER_INTERFACE)
    }

    fn methods(&self) -> Vec<String> {
        vec!["send".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("send")
            .then(|| objects::send(&*self.0, arguments))
    }
}

/// The mailer a PHP value holds, if it is a mailer service.
pub fn mailer_of(value: &Value) -> Option<Arc<dyn MailerInterface>> {
    let object = value.as_object()?.downcast_ref::<MailerObject>()?;
    Some(Arc::clone(&object.0) as Arc<dyn MailerInterface>)
}

/// `new Mailer($transport, $bus, $dispatcher)`.
fn new_mailer(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{MAILER}::__construct");
    let transport_value = argument(arguments, 0, "transport");
    let transport = transport_of(&transport_value).ok_or_else(|| {
        type_error(
            &method,
            1,
            "transport",
            TRANSPORT_INTERFACE,
            &transport_value,
        )
    })?;
    let bus_value = argument(arguments, 1, "bus");
    let bus = if bus_value.is_null() {
        None
    } else {
        Some(bus_of(&bus_value).ok_or_else(|| {
            type_error(
                &method,
                2,
                "bus",
                "?Symfony\\Component\\Messenger\\MessageBusInterface",
                &bus_value,
            )
        })?)
    };
    let dispatcher = dispatcher_of(&argument(arguments, 2, "dispatcher"));
    Ok(Value::new_object(MailerObject(Arc::new(Mailer::with_bus(
        transport, bus, dispatcher,
    )))))
}

/// `new MessageHandler($transport)`: the handler the bus calls.
fn new_message_handler(arguments: &PhpArray) -> Result<Value> {
    let transport_value = argument(arguments, 0, "transport");
    let transport = transport_of(&transport_value).ok_or_else(|| {
        type_error(
            &format!("{}::__construct", MessageHandler::CLASS),
            1,
            "transport",
            TRANSPORT_INTERFACE,
            &transport_value,
        )
    })?;
    let descriptor = MessageHandler::new(transport).descriptor();
    Ok(HandlerObject::value(
        MessageHandler::CLASS,
        Arc::clone(descriptor.get_handler()),
    ))
}

/// An address argument: a string (an `Address` object is not a value
/// here).
fn address_argument(value: &Value) -> Option<AddressArg> {
    text(value).map(AddressArg::from)
}

/// `new EnvelopeListener($sender, $recipients, $allowedRecipients)`.
fn new_envelope_listener(arguments: &PhpArray) -> Result<Value> {
    let sender = argument(arguments, 0, "sender");
    let sender = if sender.is_null() {
        None
    } else {
        address_argument(&sender)
    };
    let recipients = argument(arguments, 1, "recipients");
    let recipients: Option<Vec<AddressArg>> = recipients
        .as_array()
        .map(|list| list.values().filter_map(address_argument).collect());
    let allowed = argument(arguments, 2, "allowedRecipients")
        .as_array()
        .map_or_default(|list| list.values().filter_map(text).collect());
    let listener =
        EnvelopeListener::new(sender, recipients, allowed).map_err(|e| container_error(&e))?;
    Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
}

/// `new MessageListener($headers, $renderer, $headerRules)`.
fn new_message_listener(arguments: &PhpArray) -> Result<Value> {
    let method = format!("{}::__construct", MessageListener::CLASS);
    let headers_value = argument(arguments, 0, "headers");
    let headers = if headers_value.is_null() {
        None
    } else {
        Some(HeadersObject::of(&headers_value).ok_or_else(|| {
            type_error(
                &method,
                1,
                "headers",
                &format!("?{HEADERS}"),
                &headers_value,
            )
        })?)
    };
    let renderer_value = argument(arguments, 1, "renderer");
    let renderer = if renderer_value.is_null() {
        None
    } else {
        Some(BodyRendererObject::of(&renderer_value).ok_or_else(|| {
            type_error(
                &method,
                2,
                "renderer",
                &format!("?{BODY_RENDERER_INTERFACE}"),
                &renderer_value,
            )
        })?)
    };
    let rules: Vec<(String, i64)> = argument(arguments, 2, "headerRules")
        .as_array()
        .map_or_else(
            || {
                MessageListener::DEFAULT_RULES
                    .iter()
                    .map(|(name, rule)| ((*name).to_owned(), *rule))
                    .collect()
            },
            |rules| {
                rules
                    .iter()
                    .map(|(name, rule)| {
                        (
                            String::from_utf8_lossy(&name.bytes()).into_owned(),
                            php2rs_compatibility_tools::value::ops::to_int(rule),
                        )
                    })
                    .collect()
            },
        );
    let rules: Vec<(&str, i64)> = rules.iter().map(|(name, rule)| (&**name, *rule)).collect();
    let listener =
        MessageListener::new(headers, renderer, &rules).map_err(|e| container_error(&e))?;
    Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
}

/// `new DkimSignedMessageListener($signer)`.
fn new_dkim_signed_message_listener(arguments: &PhpArray) -> Result<Value> {
    let signer_value = argument(arguments, 0, "signer");
    let signer = DkimSignerObject::of(&signer_value).ok_or_else(|| {
        type_error(
            &format!("{DKIM_SIGNED_MESSAGE_LISTENER}::__construct"),
            1,
            "signer",
            DKIM_SIGNER,
            &signer_value,
        )
    })?;
    Ok(CallableObject::subscriber(Arc::new(DkimSignedMessageListener::new(signer))).into_value())
}

/// `new SmimeSignedMessageListener($signer)`.
fn new_smime_signed_message_listener(arguments: &PhpArray) -> Result<Value> {
    let signer_value = argument(arguments, 0, "signer");
    let signer = SMimeSignerObject::of(&signer_value).ok_or_else(|| {
        type_error(
            &format!("{SMIME_SIGNED_MESSAGE_LISTENER}::__construct"),
            1,
            "signer",
            symfony_mime::crypto::SMimeSigner::CLASS,
            &signer_value,
        )
    })?;
    Ok(CallableObject::subscriber(Arc::new(SmimeSignedMessageListener::new(signer))).into_value())
}

/// The certificate repository a service is: its
/// `findCertificatePathFor()` method, called by name.
struct ObjectCertificateRepository(Value);

impl SmimeCertificateRepositoryInterface for ObjectCertificateRepository {
    fn find_certificate_path_for(&self, email: &str) -> crate::exception::Result<Option<String>> {
        let path = call_method(
            &self.0,
            "findCertificatePathFor",
            &[Value::from(email.to_owned())],
        )
        .map_err(|e| {
            symfony_mime::Error::foreign(
                vec![e.class(), "Exception".to_owned(), "Throwable".to_owned()],
                e.message(),
            )
        })?;
        Ok(if path.is_null() { None } else { text(&path) })
    }
}

/// The `$onMissingCertificate` argument (`send_unencrypted` by default).
fn on_missing_certificate(value: &Value) -> OnMissingCertificate {
    let Some(value) = text(value) else {
        return OnMissingCertificate::default();
    };
    [
        OnMissingCertificate::SendUnencrypted,
        OnMissingCertificate::Fail,
        OnMissingCertificate::Skip,
    ]
    .into_iter()
    .find(|mode| mode.as_str() == value)
    // PHP goes on with the encryption for every other string
    .unwrap_or(OnMissingCertificate::Encrypt)
}

/// `new SmimeEncryptedMessageListener($smimeRepository, $cipher,
/// $onMissingCertificate, $encryptForSender, $logger)`.
fn new_smime_encrypted_message_listener(arguments: &PhpArray) -> Result<Value> {
    let repository = argument(arguments, 0, "smimeRepository");
    if !repository
        .as_object()
        .is_some_and(|object| object.instance_of(SMIME_CERTIFICATE_REPOSITORY_INTERFACE))
    {
        return Err(type_error(
            &format!("{SMIME_ENCRYPTED_MESSAGE_LISTENER}::__construct"),
            1,
            "smimeRepository",
            SMIME_CERTIFICATE_REPOSITORY_INTERFACE,
            &repository,
        ));
    }
    let cipher = argument(arguments, 1, "cipher");
    let cipher =
        (!cipher.is_null()).then(|| php2rs_compatibility_tools::value::ops::to_int(&cipher));
    let listener = SmimeEncryptedMessageListener::new(
        Arc::new(ObjectCertificateRepository(repository)),
        cipher,
        on_missing_certificate(&argument(arguments, 2, "onMissingCertificate")),
        argument(arguments, 3, "encryptForSender").is_truthy(),
        logger_of(&argument(arguments, 4, "logger")),
    );
    Ok(CallableObject::subscriber(Arc::new(listener)).into_value())
}

/// `new MessageLoggerListener($disabled)`: with `reset()`
/// (`kernel.reset`).
fn new_message_logger_listener(arguments: &PhpArray) -> Result<Value> {
    let disabled_value = argument(arguments, 0, "disabled");
    let disabled: Option<Disabled> = if disabled_value.is_null() {
        None
    } else {
        let Some(disabled) = Closure::from_value(&disabled_value).cloned() else {
            return Err(type_error(
                &format!("{}::__construct", MessageLoggerListener::CLASS),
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
    Ok(message_logger_listener_value(Arc::new(
        MessageLoggerListener::new(disabled),
    )))
}

/// The PHP object of `listener`, whose clone has its own events.
fn message_logger_listener_value(listener: Arc<MessageLoggerListener>) -> Value {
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
        .with_clone(move || message_logger_listener_value(Arc::new((*copied).clone())))
        .into_value()
}

/// The `MessageLoggerListener` a PHP value holds, if it is one.
pub fn message_logger_listener_of(value: &Value) -> Option<Arc<MessageLoggerListener>> {
    let object = callable_of(value)?;
    let any: Arc<dyn std::any::Any + Send + Sync> = object;
    any.downcast::<MessageLoggerListener>().ok()
}

/// `find...PathFor($email)` of a repository in memory.
type FindPath = Box<dyn Fn(&str) -> crate::Result<Option<String>> + Send + Sync>;

/// A repository in memory of the class `class`, whose `method` `find` is;
/// the listeners call it by name.
fn in_memory_repository(
    class: &'static str,
    interface: &'static [&'static str],
    method: &'static [&'static str],
    find: FindPath,
) -> Value {
    Service::new(class, find)
        .implementing(interface)
        .with_methods(method, |find, _, arguments| {
            let email = arguments.first().and_then(text).unwrap_or_default();
            Some(
                find(&email)
                    .map(|path| path.map_or(Value::Null, Value::from))
                    .map_err(|e| thrown(&e)),
            )
        })
        .into_value()
}

/// The paths of a repository in memory by email address.
fn paths(files: &Value) -> Vec<(String, String)> {
    files.as_array().map_or_default(|files| {
        files
            .iter()
            .map(|(email, path)| {
                (
                    String::from_utf8_lossy(&email.bytes()).into_owned(),
                    text(path).unwrap_or_default(),
                )
            })
            .collect()
    })
}

/// `new InMemorySmimeCertificateRepository($certificates)`.
fn new_in_memory_smime_certificate_repository(arguments: &PhpArray) -> Value {
    let repository =
        InMemorySmimeCertificateRepository::new(paths(&argument(arguments, 0, "certificates")));
    in_memory_repository(
        IN_MEMORY_SMIME_CERTIFICATE_REPOSITORY,
        &[SMIME_CERTIFICATE_REPOSITORY_INTERFACE],
        &["findCertificatePathFor"],
        Box::new(move |email| repository.find_certificate_path_for(email)),
    )
}

/// `new TrackingHeader($opens, $clicks)`.
fn new_tracking_header(arguments: &PhpArray) -> Result<Value> {
    let flag = |position, name| match argument(arguments, position, name) {
        Value::Null => None,
        flag => Some(flag.is_truthy()),
    };
    let header = TrackingHeader::create(flag(0, "opens"), flag(1, "clicks"))
        .map_err(|e| container_error(&e.into()))?;
    Ok(header_value(TrackingHeader::CLASS, header.into()))
}

/// Adds `class` to `registry` with `constructor`, keeping what the
/// registry knows of it.
fn add(
    registry: &mut ClassRegistry,
    class: &str,
    interfaces: &[&str],
    constructor: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(
            || ClassMetadata::class(class).with_interfaces(interfaces),
            |c| (*c).clone(),
        )
        .with_constructor(constructor);
    registry.add_class(metadata);
}

/// Declares to `registry` the classes and interfaces of the mailer
/// services, with their constructors.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_interfaces(
        registry,
        &[
            MAILER_INTERFACE,
            TRANSPORT_INTERFACE,
            TRANSPORT_FACTORY_INTERFACE,
            SMIME_CERTIFICATE_REPOSITORY_INTERFACE,
            PGP_PUBLIC_KEY_REPOSITORY_INTERFACE,
            RESET_INTERFACE,
        ],
    );
    add(registry, MAILER, &[MAILER_INTERFACE], new_mailer);
    add(registry, TRANSPORT, &[], new_transport);
    if registry.class(TRANSPORTS).is_none() {
        registry
            .add_class(ClassMetadata::class(TRANSPORTS).with_interfaces(&[TRANSPORT_INTERFACE]));
    }
    if registry.class(ABSTRACT_TRANSPORT_FACTORY).is_none() {
        registry.add_class(
            ClassMetadata::class(ABSTRACT_TRANSPORT_FACTORY)
                .with_abstract(true)
                .with_interfaces(&[TRANSPORT_FACTORY_INTERFACE]),
        );
    }
    add_transport_factory(registry, NULL_TRANSPORT_FACTORY, NullTransportFactory::new);
    add_transport_factory(
        registry,
        SendmailTransportFactory::CLASS,
        SendmailTransportFactory::new,
    );
    add_transport_factory(
        registry,
        EsmtpTransportFactory::CLASS,
        EsmtpTransportFactory::new,
    );
    add_transport_factory(
        registry,
        NativeTransportFactory::CLASS,
        NativeTransportFactory::new,
    );
    add(registry, MessageHandler::CLASS, &[], new_message_handler);
    declare_handler(
        registry,
        MessageHandler::CLASS,
        "Symfony\\Component\\Mailer\\Messenger\\SendEmailMessage",
    );
    add(registry, TrackingHeader::CLASS, &[], new_tracking_header);
    add(
        registry,
        IN_MEMORY_SMIME_CERTIFICATE_REPOSITORY,
        &[SMIME_CERTIFICATE_REPOSITORY_INTERFACE],
        |a| Ok(new_in_memory_smime_certificate_repository(a)),
    );
    register_listeners(registry);
    #[cfg(feature = "pgp")]
    pgp_services::register_classes(registry);
    #[cfg(feature = "console")]
    register_command(registry);
    #[cfg(feature = "data-collector")]
    collector::register_classes(registry);
}

/// The listeners.
fn register_listeners(registry: &mut ClassRegistry) {
    let subscriber = &[EVENT_SUBSCRIBER_INTERFACE];
    add_interfaces(registry, subscriber);
    let on_message = |priority: i64| {
        [(
            MessageEvent::CLASS,
            Subscription::Prioritized("onMessage", priority),
        )]
    };
    for class in [MessageListener::CLASS, MESSENGER_TRANSPORT_LISTENER] {
        declare_subscriber(
            registry,
            class,
            [(MessageEvent::CLASS, Subscription::Method("onMessage"))],
        );
    }
    for (class, priority) in [
        (ENVELOPE_LISTENER, -255),
        (MessageLoggerListener::CLASS, -255),
        (
            DKIM_SIGNED_MESSAGE_LISTENER,
            DkimSignedMessageListener::PRIORITY,
        ),
        (
            SMIME_SIGNED_MESSAGE_LISTENER,
            SmimeSignedMessageListener::PRIORITY,
        ),
        (
            SMIME_ENCRYPTED_MESSAGE_LISTENER,
            SmimeEncryptedMessageListener::PRIORITY,
        ),
    ] {
        declare_subscriber(registry, class, on_message(priority));
    }
    add(
        registry,
        ENVELOPE_LISTENER,
        subscriber,
        new_envelope_listener,
    );
    add(
        registry,
        MessageListener::CLASS,
        subscriber,
        new_message_listener,
    );
    add(
        registry,
        DKIM_SIGNED_MESSAGE_LISTENER,
        subscriber,
        new_dkim_signed_message_listener,
    );
    add(
        registry,
        SMIME_SIGNED_MESSAGE_LISTENER,
        subscriber,
        new_smime_signed_message_listener,
    );
    add(
        registry,
        SMIME_ENCRYPTED_MESSAGE_LISTENER,
        subscriber,
        new_smime_encrypted_message_listener,
    );
    add(
        registry,
        MessageLoggerListener::CLASS,
        &[EVENT_SUBSCRIBER_INTERFACE, RESET_INTERFACE],
        new_message_logger_listener,
    );
    add(registry, MESSENGER_TRANSPORT_LISTENER, subscriber, |_| {
        Ok(CallableObject::subscriber(Arc::new(MessengerTransportListener)).into_value())
    });
}

/// The `mailer:test` command (feature `console`).
#[cfg(feature = "console")]
fn register_command(registry: &mut ClassRegistry) {
    use symfony_console::application::SharedCommand;
    use symfony_dependency_injection::exception::from_thrown;

    use crate::command::mailer_test_command::MailerTestCommand;

    add(registry, MailerTestCommand::CLASS, &[], |arguments| {
        let transport_value = argument(arguments, 0, "transport");
        let transport = transport_of(&transport_value).ok_or_else(|| {
            type_error(
                &format!("{}::__construct", MailerTestCommand::CLASS),
                1,
                "transport",
                TRANSPORT_INTERFACE,
                &transport_value,
            )
        })?;
        let command = MailerTestCommand::command(transport)
            .map_err(|error| from_thrown(error.class(), error.message()))?;
        Ok(SharedCommand::new(command).to_value())
    });
}

/// The `mailer.data_collector` service (feature `data-collector`).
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

    use super::{add, argument, message_logger_listener_of, type_error};
    use crate::data_collector::MessageDataCollector;
    use crate::event_listener::message_logger_listener::MessageLoggerListener;

    /// `new MessageDataCollector($logger)`.
    fn new_message_data_collector(arguments: &PhpArray) -> Result<Value> {
        let logger_value = argument(arguments, 0, "logger");
        let logger = message_logger_listener_of(&logger_value).ok_or_else(|| {
            type_error(
                &format!("{}::__construct", MessageDataCollector::CLASS),
                1,
                "logger",
                MessageLoggerListener::CLASS,
                &logger_value,
            )
        })?;
        Ok(collector_value(
            MessageDataCollector::CLASS,
            collector(Box::new(MessageDataCollector::new(logger))),
            COLLECTOR,
            Vec::new(),
            None,
        ))
    }

    /// Declares the collector's constructor, and its class to the
    /// profiler storages.
    pub(super) fn register_classes(registry: &mut ClassRegistry) {
        register_collector_class(
            MessageDataCollector::CLASS,
            Arc::new(|data| Box::new(MessageDataCollector::from_serialized(data))),
        );
        add(
            registry,
            MessageDataCollector::CLASS,
            &[],
            new_message_data_collector,
        );
    }
}
