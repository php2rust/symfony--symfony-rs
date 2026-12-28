//! The run-time services of `WebhookBundle` (feature
//! `dependency-injection`): the constructors of the transports, the request
//! configurators, the payload serializers, the request parser, the
//! controller and the request factory of the tests.
//!
//! A service of an interface is a [`Service`] of its shared trait object:
//! [`transport_of`], [`parser_of`] and the like read it, and
//! [`parser_value`] makes an application's own request parser one. A
//! signature format in a definition is the enum case of PHP
//! ([`signature_format_value`]).
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use symfony_clock::SharedClock;
use symfony_clock::object::clock_of;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::bundle_support::service::{
    Service, add_class, add_interfaces, argument, string_argument, type_error,
};
use symfony_dependency_injection::class_metadata::{
    ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject,
};
use symfony_messenger::dependency_injection::services::{
    HandlerObject, MESSAGE_BUS_INTERFACE, bus_of, declare_handler,
};
use symfony_serializer::dependency_injection::component_of;
use symfony_serializer::{
    Component, Context, Error as SerializerError, Result as SerializerResult, SerializerInterface,
};

use crate::client::{RequestParser, RequestParserInterface};
use crate::controller::{ParserEntry, WebhookController};
use crate::messenger::SendWebhookHandler;
use crate::server::{
    HeaderSignatureConfigurator, HeadersConfigurator, JsonBodyConfigurator,
    NativeJsonPayloadSerializer, PayloadSerializerInterface, RequestConfiguratorInterface,
    SerializerPayloadSerializer, SignatureFormat, TraceableTransport, Transport,
    TransportInterface,
};
use crate::test::RequestFactory;

/// `RequestParserInterface::class`.
pub const REQUEST_PARSER_INTERFACE: &str =
    "Symfony\\Component\\Webhook\\Client\\RequestParserInterface";
/// `RequestParser::class`.
pub const REQUEST_PARSER: &str = "Symfony\\Component\\Webhook\\Client\\RequestParser";
/// `WebhookController::class`.
pub const WEBHOOK_CONTROLLER: &str = "Symfony\\Component\\Webhook\\Controller\\WebhookController";
/// `RequestFactory::class`.
pub const REQUEST_FACTORY: &str = "Symfony\\Component\\Webhook\\Test\\RequestFactory";
const PAYLOAD_CONVERTER_INTERFACE: &str =
    "Symfony\\Component\\RemoteEvent\\PayloadConverterInterface";
const TRANSPORT_INTERFACE: &str = "Symfony\\Component\\Webhook\\Server\\TransportInterface";
const TRANSPORT: &str = "Symfony\\Component\\Webhook\\Server\\Transport";
const TRACEABLE_TRANSPORT: &str = "Symfony\\Component\\Webhook\\Server\\TraceableTransport";
const REQUEST_CONFIGURATOR_INTERFACE: &str =
    "Symfony\\Component\\Webhook\\Server\\RequestConfiguratorInterface";
const HEADERS_CONFIGURATOR: &str = "Symfony\\Component\\Webhook\\Server\\HeadersConfigurator";
const JSON_BODY_CONFIGURATOR: &str = "Symfony\\Component\\Webhook\\Server\\JsonBodyConfigurator";
const HEADER_SIGNATURE_CONFIGURATOR: &str =
    "Symfony\\Component\\Webhook\\Server\\HeaderSignatureConfigurator";
const PAYLOAD_SERIALIZER_INTERFACE: &str =
    "Symfony\\Component\\Webhook\\Server\\PayloadSerializerInterface";
const NATIVE_JSON_PAYLOAD_SERIALIZER: &str =
    "Symfony\\Component\\Webhook\\Server\\NativeJsonPayloadSerializer";
const SERIALIZER_PAYLOAD_SERIALIZER: &str =
    "Symfony\\Component\\Webhook\\Server\\SerializerPayloadSerializer";
const SERIALIZER_INTERFACE: &str = "Symfony\\Component\\Serializer\\SerializerInterface";
const SIGNATURE_FORMAT: &str = "Symfony\\Component\\Webhook\\Server\\SignatureFormat";

/// The state of a transport service.
struct TransportService {
    transport: Arc<dyn TransportInterface>,
    traceable: Option<Arc<TraceableTransport>>,
}

/// The transport a PHP value holds.
pub fn transport_of(value: &Value) -> Option<Arc<dyn TransportInterface>> {
    Service::<TransportService>::of(value).map(|service| Arc::clone(&service.transport))
}

/// The `TraceableTransport` a PHP value holds.
pub fn traceable_transport_of(value: &Value) -> Option<Arc<TraceableTransport>> {
    Service::<TransportService>::of(value)?.traceable.clone()
}

/// An application's request parser of class `class`, as a PHP value.
pub fn parser_value(class: &str, parser: Arc<dyn RequestParserInterface>) -> Value {
    Service::new(class, parser)
        .implementing(&[REQUEST_PARSER_INTERFACE])
        .into_value()
}

/// Declares to `registry` the request parser `class` of a bridge and its
/// payload converter: `parameters` are the names and the types of the
/// parser's constructor, `make` its constructor.
pub fn add_request_parser(
    registry: &mut ClassRegistry,
    (class, converter): (&'static str, &'static str),
    parameters: &[(&str, &str)],
    make: fn(&PhpArray) -> Arc<dyn RequestParserInterface>,
) {
    add_class(
        registry,
        converter,
        &[PAYLOAD_CONVERTER_INTERFACE],
        move |_| {
            Ok(Service::new(converter, ())
                .implementing(&[PAYLOAD_CONVERTER_INTERFACE])
                .into_value())
        },
    );
    declare_parser(registry, class, parameters, 1, make);
}

/// Declares to `registry` the request parser `class` of a bridge that has
/// no payload converter: each of its `parameters` has a default value.
pub fn add_plain_request_parser(
    registry: &mut ClassRegistry,
    class: &'static str,
    parameters: &[(&str, &str)],
    make: fn(&PhpArray) -> Arc<dyn RequestParserInterface>,
) {
    declare_parser(registry, class, parameters, 0, make);
}

/// Declares the parser `class`, the first `required` of whose parameters
/// have no default value.
fn declare_parser(
    registry: &mut ClassRegistry,
    class: &'static str,
    parameters: &[(&str, &str)],
    required: usize,
    make: fn(&PhpArray) -> Arc<dyn RequestParserInterface>,
) {
    add_class(registry, class, &[REQUEST_PARSER_INTERFACE], move |a| {
        Ok(parser_value(class, make(a)))
    });
    if let Some(known) = registry.class(class) {
        let parameters = parameters
            .iter()
            .enumerate()
            .map(|(i, (name, ty))| {
                let parameter = ParameterMetadata::new(name, Some(ty));
                if i < required {
                    parameter
                } else {
                    parameter.with_default(Value::Null)
                }
            })
            .collect();
        registry.add_class(
            (*known)
                .clone()
                .with_method(MethodMetadata::public("__construct").with_parameters(parameters)),
        );
    }
}

/// Declares the constant `name` of the class `class`.
pub fn add_class_constant(registry: &mut ClassRegistry, class: &str, name: &str, value: &Value) {
    if let Some(known) = registry.class(class) {
        registry.add_class((*known).clone().with_constant(name, value.clone()));
    }
}

/// The request parser a PHP value holds.
pub fn parser_of(value: &Value) -> Option<Arc<dyn RequestParserInterface>> {
    Service::<Arc<dyn RequestParserInterface>>::of(value).cloned()
}

/// The `WebhookController` a PHP value holds.
pub fn controller_of(value: &Value) -> Option<&WebhookController> {
    Service::<WebhookController>::of(value)
}

/// The `RequestFactory` a PHP value holds.
pub fn request_factory_of(value: &Value) -> Option<&RequestFactory> {
    Service::<RequestFactory>::of(value)
}

/// `SignatureFormat::Legacy` and its like, as a PHP value.
pub fn signature_format_value(format: SignatureFormat) -> Value {
    let name = match format {
        SignatureFormat::Legacy => "Legacy",
        SignatureFormat::Standard => "Standard",
        SignatureFormat::Transitional => "Transitional",
    };
    Value::new_object(EnumCase::new(
        SIGNATURE_FORMAT,
        name,
        Some(Value::from(format.value())),
    ))
}

/// A `SignatureFormat $format = SignatureFormat::Legacy` argument.
fn format_argument(
    arguments: &PhpArray,
    class: &str,
    position: i64,
    name: &str,
) -> Result<SignatureFormat> {
    let given = argument(arguments, position, name);
    if given.is_null() {
        return Ok(SignatureFormat::Legacy);
    }
    given
        .as_object()
        .and_then(|object| object.downcast_ref::<EnumCase>())
        .and_then(EnumCase::value)
        .and_then(Value::to_php_string)
        .and_then(|value| SignatureFormat::try_from_value(&value.to_string_lossy()))
        .ok_or_else(|| type_error(class, position, name, SIGNATURE_FORMAT, &given))
}

/// A `string` argument with a default.
fn string_or(arguments: &PhpArray, position: i64, name: &str, default: &str) -> String {
    string_argument(arguments, position, name).unwrap_or_else(|| default.to_owned())
}

/// The `?ClockInterface $clock` argument.
fn clock_argument(arguments: &PhpArray, position: i64) -> Option<SharedClock> {
    clock_of(&argument(arguments, position, "clock"))
}

/// The argument that `read` takes from its value.
fn required<T>(
    arguments: &PhpArray,
    class: &str,
    (position, name, ty): (i64, &str, &str),
    read: impl Fn(&Value) -> Option<T>,
) -> Result<T> {
    let given = argument(arguments, position, name);
    read(&given).ok_or_else(|| type_error(class, position, name, ty, &given))
}

/// A `RequestConfiguratorInterface` argument.
fn configurator_argument(
    arguments: &PhpArray,
    position: i64,
    name: &str,
) -> Result<Arc<dyn RequestConfiguratorInterface>> {
    required(
        arguments,
        TRANSPORT,
        (position, name, REQUEST_CONFIGURATOR_INTERFACE),
        |value| Service::<Arc<dyn RequestConfiguratorInterface>>::of(value).cloned(),
    )
}

/// A component that is a `SerializerInterface`.
struct ServiceSerializer(Component);

impl ServiceSerializer {
    /// The serializer, or the `TypeError` of a component that is none.
    fn serializer(&self) -> SerializerResult<&dyn SerializerInterface> {
        self.0.as_serializer().ok_or_else(|| {
            SerializerError::from(Thrown::new(
                "TypeError",
                format!("{} is no {SERIALIZER_INTERFACE}", self.0.debug_type()),
                0,
            ))
        })
    }
}

impl SerializerInterface for ServiceSerializer {
    fn serialize(
        &self,
        data: &Value,
        format: &str,
        context: &Context,
    ) -> SerializerResult<PhpString> {
        self.serializer()?.serialize(data, format, context)
    }

    fn deserialize(
        &self,
        data: &Value,
        ty: &str,
        format: &str,
        context: &Context,
    ) -> SerializerResult<Value> {
        self.serializer()?.deserialize(data, ty, format, context)
    }
}

/// The serializer a PHP value holds.
fn serializer_of(value: &Value) -> Option<Arc<dyn SerializerInterface>> {
    component_of(value)
        .filter(|component| component.as_serializer().is_some())
        .map(|component| Arc::new(ServiceSerializer(component)) as _)
}

/// `new Transport($client, $headers, $body, $signer)`.
fn new_transport(arguments: &PhpArray) -> Result<Value> {
    let client = required(
        arguments,
        TRANSPORT,
        (0, "client", HTTP_CLIENT_INTERFACE),
        HttpClientObject::of,
    )?;
    let transport = Transport::new(
        Arc::new(client),
        configurator_argument(arguments, 1, "headers")?,
        configurator_argument(arguments, 2, "body")?,
        configurator_argument(arguments, 3, "signer")?,
    );
    let service = TransportService {
        transport: Arc::new(transport),
        traceable: None,
    };
    Ok(Service::new(TRANSPORT, service)
        .implementing(&[TRANSPORT_INTERFACE])
        .into_value())
}

/// `new TraceableTransport($transport)`, with `reset()`.
fn new_traceable_transport(arguments: &PhpArray) -> Result<Value> {
    let transport = required(
        arguments,
        TRACEABLE_TRANSPORT,
        (0, "transport", TRANSPORT_INTERFACE),
        transport_of,
    )?;
    let traceable = Arc::new(TraceableTransport::new(transport));
    let service = TransportService {
        transport: Arc::clone(&traceable) as _,
        traceable: Some(traceable),
    };
    Ok(Service::new(TRACEABLE_TRANSPORT, service)
        .implementing(&[
            TRANSPORT_INTERFACE,
            "Symfony\\Contracts\\Service\\ResetInterface",
        ])
        .with_methods(&["reset"], |service, _, _| {
            if let Some(traceable) = &service.traceable {
                traceable.reset();
            }
            Some(Ok(Value::Null))
        })
        .with_clone(|service| {
            let traceable = service
                .traceable
                .as_ref()
                .map(|traceable| Arc::new((**traceable).clone()));
            TransportService {
                transport: traceable.clone().map_or_else(
                    || Arc::clone(&service.transport),
                    |traceable| traceable as _,
                ),
                traceable,
            }
        })
        .into_value())
}

/// A request configurator of class `class`, as a PHP value.
fn configurator_value(class: &str, configurator: Arc<dyn RequestConfiguratorInterface>) -> Value {
    Service::new(class, configurator)
        .implementing(&[REQUEST_CONFIGURATOR_INTERFACE])
        .into_value()
}

/// `new HeadersConfigurator($eventHeaderName, $idHeaderName,
/// $timestampHeaderName, $clock, $format)`.
fn new_headers_configurator(arguments: &PhpArray) -> Result<Value> {
    let configurator = HeadersConfigurator::new(
        string_or(arguments, 0, "eventHeaderName", "Webhook-Event"),
        string_or(arguments, 1, "idHeaderName", "Webhook-Id"),
    )
    .with_timestamp_header_name(string_or(
        arguments,
        2,
        "timestampHeaderName",
        "Webhook-Timestamp",
    ))
    .with_clock(clock_argument(arguments, 3))
    .with_format(format_argument(
        arguments,
        HEADERS_CONFIGURATOR,
        4,
        "format",
    )?);
    Ok(configurator_value(
        HEADERS_CONFIGURATOR,
        Arc::new(configurator),
    ))
}

/// `new JsonBodyConfigurator($payloadSerializer, $format)`.
fn new_json_body_configurator(arguments: &PhpArray) -> Result<Value> {
    let given = argument(arguments, 0, "payloadSerializer");
    let serializer = Service::<Arc<dyn PayloadSerializerInterface>>::of(&given).cloned();
    let configurator = if let Some(serializer) = serializer {
        JsonBodyConfigurator::new(serializer)
    } else {
        let serializer = serializer_of(&given).ok_or_else(|| {
            type_error(
                JSON_BODY_CONFIGURATOR,
                0,
                "payloadSerializer",
                &format!("{SERIALIZER_INTERFACE}|{PAYLOAD_SERIALIZER_INTERFACE}"),
                &given,
            )
        })?;
        JsonBodyConfigurator::with_serializer(serializer)
    }
    .with_format(format_argument(
        arguments,
        JSON_BODY_CONFIGURATOR,
        1,
        "format",
    )?);
    Ok(configurator_value(
        JSON_BODY_CONFIGURATOR,
        Arc::new(configurator),
    ))
}

/// `new HeaderSignatureConfigurator($algo, $signatureHeaderName, $format,
/// $timestampHeaderName)`.
fn new_header_signature_configurator(arguments: &PhpArray) -> Result<Value> {
    let configurator = HeaderSignatureConfigurator::new(
        string_or(arguments, 0, "algo", "sha256"),
        string_or(arguments, 1, "signatureHeaderName", "Webhook-Signature"),
    )
    .with_format(format_argument(
        arguments,
        HEADER_SIGNATURE_CONFIGURATOR,
        2,
        "format",
    )?)
    .with_timestamp_header_name(string_or(
        arguments,
        3,
        "timestampHeaderName",
        "Webhook-Timestamp",
    ));
    Ok(configurator_value(
        HEADER_SIGNATURE_CONFIGURATOR,
        Arc::new(configurator),
    ))
}

/// A payload serializer of class `class`, as a PHP value.
fn payload_serializer_value(class: &str, serializer: Arc<dyn PayloadSerializerInterface>) -> Value {
    Service::new(class, serializer)
        .implementing(&[PAYLOAD_SERIALIZER_INTERFACE])
        .into_value()
}

/// `new SerializerPayloadSerializer($serializer)`.
fn new_serializer_payload_serializer(arguments: &PhpArray) -> Result<Value> {
    let serializer = required(
        arguments,
        SERIALIZER_PAYLOAD_SERIALIZER,
        (0, "serializer", SERIALIZER_INTERFACE),
        serializer_of,
    )?;
    Ok(payload_serializer_value(
        SERIALIZER_PAYLOAD_SERIALIZER,
        Arc::new(SerializerPayloadSerializer::new(serializer)),
    ))
}

/// `new RequestParser($algo, $signatureHeaderName, $eventHeaderName,
/// $idHeaderName, $timestampHeaderName, $format, $timestampTolerance,
/// $clock)`.
fn new_request_parser(arguments: &PhpArray) -> Result<Value> {
    let tolerance = match argument(arguments, 6, "timestampTolerance") {
        Value::Null => 300,
        Value::Int(tolerance) => tolerance,
        given => {
            return Err(type_error(
                REQUEST_PARSER,
                6,
                "timestampTolerance",
                "int",
                &given,
            ));
        }
    };
    let parser = RequestParser::new(
        string_or(arguments, 0, "algo", "sha256"),
        string_or(arguments, 1, "signatureHeaderName", "Webhook-Signature"),
        string_or(arguments, 2, "eventHeaderName", "Webhook-Event"),
        string_or(arguments, 3, "idHeaderName", "Webhook-Id"),
    )
    .with_timestamp_header_name(string_or(
        arguments,
        4,
        "timestampHeaderName",
        "Webhook-Timestamp",
    ))
    .with_format(format_argument(arguments, REQUEST_PARSER, 5, "format")?)
    .with_timestamp_tolerance(tolerance)
    .with_clock(clock_argument(arguments, 7));
    Ok(parser_value(REQUEST_PARSER, Arc::new(parser)))
}

/// `new WebhookController($parsers, $bus)`.
fn new_webhook_controller(arguments: &PhpArray) -> Result<Value> {
    let bus = required(
        arguments,
        WEBHOOK_CONTROLLER,
        (1, "bus", MESSAGE_BUS_INTERFACE),
        bus_of,
    )?;
    let mut parsers = Vec::new();
    let given = argument(arguments, 0, "parsers");
    for (ty, entry) in given.as_array().into_iter().flatten() {
        let parser = config::at(entry, "parser");
        let parser = parser_of(parser).ok_or_else(|| {
            type_error(
                WEBHOOK_CONTROLLER,
                0,
                "parsers",
                REQUEST_PARSER_INTERFACE,
                parser,
            )
        })?;
        parsers.push((
            config::key(ty),
            ParserEntry::new(parser, config::string(config::at(entry, "secret"))),
        ));
    }
    Ok(Service::new(WEBHOOK_CONTROLLER, WebhookController::new(parsers, bus)).into_value())
}

/// `new SendWebhookHandler($transport)`.
fn new_send_webhook_handler(arguments: &PhpArray) -> Result<Value> {
    let transport = required(
        arguments,
        SendWebhookHandler::CLASS,
        (0, "transport", TRANSPORT_INTERFACE),
        transport_of,
    )?;
    let handler = SendWebhookHandler::new(transport).descriptor();
    Ok(HandlerObject::value(
        SendWebhookHandler::CLASS,
        Arc::clone(handler.get_handler()),
    ))
}

/// `new RequestFactory($secrets, $algo, $signatureHeaderName,
/// $eventHeaderName, $idHeaderName, $timestampHeaderName, $format, $clock)`.
fn new_request_factory(arguments: &PhpArray) -> Result<Value> {
    let secrets = argument(arguments, 0, "secrets");
    let secrets: Vec<(String, String)> = secrets
        .as_array()
        .into_iter()
        .flatten()
        .map(|(ty, secret)| (config::key(ty), config::string(secret)))
        .collect();
    let factory = RequestFactory::new(secrets)
        .with_algo(string_or(arguments, 1, "algo", "sha256"))
        .with_header_names(
            string_or(arguments, 2, "signatureHeaderName", "Webhook-Signature"),
            string_or(arguments, 3, "eventHeaderName", "Webhook-Event"),
            string_or(arguments, 4, "idHeaderName", "Webhook-Id"),
            string_or(arguments, 5, "timestampHeaderName", "Webhook-Timestamp"),
        )
        .with_format(format_argument(arguments, REQUEST_FACTORY, 6, "format")?)
        .with_clock(clock_argument(arguments, 7));
    Ok(Service::new(REQUEST_FACTORY, factory).into_value())
}

/// Declares to `registry` the constructors of the bundle's services.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_interfaces(registry, &[PAYLOAD_SERIALIZER_INTERFACE]);
    let transport = &[TRANSPORT_INTERFACE];
    add_class(registry, TRANSPORT, transport, new_transport);
    add_class(
        registry,
        TRACEABLE_TRANSPORT,
        transport,
        new_traceable_transport,
    );
    let configurator = &[REQUEST_CONFIGURATOR_INTERFACE];
    add_class(
        registry,
        HEADERS_CONFIGURATOR,
        configurator,
        new_headers_configurator,
    );
    add_class(
        registry,
        JSON_BODY_CONFIGURATOR,
        configurator,
        new_json_body_configurator,
    );
    add_class(
        registry,
        HEADER_SIGNATURE_CONFIGURATOR,
        configurator,
        new_header_signature_configurator,
    );
    let serializer = &[PAYLOAD_SERIALIZER_INTERFACE];
    add_class(registry, NATIVE_JSON_PAYLOAD_SERIALIZER, serializer, |_| {
        Ok(payload_serializer_value(
            NATIVE_JSON_PAYLOAD_SERIALIZER,
            Arc::new(NativeJsonPayloadSerializer),
        ))
    });
    add_class(
        registry,
        SERIALIZER_PAYLOAD_SERIALIZER,
        serializer,
        new_serializer_payload_serializer,
    );
    add_class(
        registry,
        REQUEST_PARSER,
        &[REQUEST_PARSER_INTERFACE],
        new_request_parser,
    );
    add_class(registry, WEBHOOK_CONTROLLER, &[], new_webhook_controller);
    add_class(
        registry,
        SendWebhookHandler::CLASS,
        &[],
        new_send_webhook_handler,
    );
    declare_handler(
        registry,
        SendWebhookHandler::CLASS,
        crate::messenger::SendWebhookMessage::CLASS,
    );
    add_class(registry, REQUEST_FACTORY, &[], new_request_factory);
}
