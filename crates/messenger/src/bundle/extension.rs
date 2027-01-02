//! `MessengerBundle::loadExtension()`: the autoconfiguration, the buses,
//! the transports and the routing.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger MessengerBundle.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::bundle_support::{Classes, attribute_argument, config};
use symfony_dependency_injection::class_metadata::{AttributeMetadata, Reflector};
use symfony_dependency_injection::compiler::ServiceLocatorTagPass;
use symfony_dependency_injection::container_builder::{AttributeConfiguratorReflector, EnvFormat};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, Error, InvalidBehavior, Reference, Result,
};

use crate::attribute::{AsMessageHandler, AsMessageMiddleware};
use crate::dependency_injection::services::{
    MESSAGE_BUS, MESSAGE_BUS_INTERFACE, SERIALIZER_INTERFACE, TRANSPORT_FACTORY_INTERFACE,
    TRANSPORT_INTERFACE,
};

/// `Symfony\Component\Console\Application`.
pub(super) const APPLICATION: &str = "Symfony\\Component\\Console\\Application";
const AS_MESSAGE: &str = "Symfony\\Component\\Messenger\\Attribute\\AsMessage";
const BATCH_HANDLER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Handler\\BatchHandlerInterface";
const STAMP_HEADER_MAPPER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\StampHeaderMapperInterface";
const CLAIM_CHECK_SERIALIZER: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\ClaimCheckSerializer";
const OUTBOX_SENDER: &str = "Symfony\\Component\\Messenger\\Transport\\Sender\\OutboxSender";
const MULTIPLIER_COOLDOWN_STRATEGY: &str =
    "Symfony\\Component\\Messenger\\Cooldown\\MultiplierCooldownStrategy";
const FAILED_MESSAGE_REPOSITORY: &str =
    "Symfony\\Component\\Messenger\\Failure\\FailedMessageRepository";
const DOCTRINE_INBOX: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Inbox\\DoctrineInbox";
const MESSENGER_INBOX_DOCTRINE_SCHEMA_LISTENER: &str =
    "Symfony\\Bridge\\Doctrine\\SchemaListener\\MessengerInboxDoctrineSchemaListener";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";
const VALIDATOR_INTERFACE: &str = "Symfony\\Component\\Validator\\Validator\\ValidatorInterface";
const LIMITER_INTERFACE: &str = "Symfony\\Component\\RateLimiter\\LimiterInterface";
const LOCK_FACTORY: &str = "Symfony\\Component\\Lock\\LockFactory";
const STOPWATCH: &str = "Symfony\\Component\\Stopwatch\\Stopwatch";
const UUID: &str = "Symfony\\Component\\Uid\\Uuid";

/// `/^(?:[a-zA-Z_\x7f-\xff][a-zA-Z0-9_\x7f-\xff]*+\\)++\*$/`: whether
/// `$message` is a namespace wildcard.
fn is_namespace_wildcard(message: &[u8]) -> bool {
    let start = |b: u8| b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f;
    message
        .strip_suffix(b"\n")
        .unwrap_or(message)
        .strip_suffix(b"\\*")
        .is_some_and(|namespace| {
            namespace.split(|b| *b == b'\\').all(|part| {
                part.split_first().is_some_and(|(first, rest)| {
                    start(*first) && rest.iter().all(|b| start(*b) || b.is_ascii_digit())
                })
            })
        })
}

/// The transport bridges whose factories get their tag when they are
/// installed: `[service id, factory class, package]`.
const TRANSPORT_FACTORIES: [(&str, &str, &str); 6] = [
    (
        "messenger.transport.amqp.factory",
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpTransportFactory",
        "symfony/amqp-messenger",
    ),
    (
        "messenger.transport.amp_sql.factory",
        "Symfony\\Component\\Messenger\\Bridge\\AmpSql\\Transport\\AmpSqlTransportFactory",
        "symfony/amp-sql-messenger",
    ),
    (
        "messenger.transport.redis.factory",
        "Symfony\\Component\\Messenger\\Bridge\\Redis\\Transport\\RedisTransportFactory",
        "symfony/redis-messenger",
    ),
    (
        "messenger.transport.sqs.factory",
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsTransportFactory",
        "symfony/amazon-sqs-messenger",
    ),
    (
        "messenger.transport.beanstalkd.factory",
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdTransportFactory",
        "symfony/beanstalkd-messenger",
    ),
    (
        "messenger.transport.mongodb.factory",
        "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Transport\\MongoDbTransportFactory",
        "symfony/mongodb-messenger",
    ),
];

/// The autoconfigured interfaces and attributes.
pub(super) fn autoconfigure(container: &mut ContainerBuilder) {
    for (interface, tag) in [
        (BATCH_HANDLER_INTERFACE, "messenger.message_handler"),
        (TRANSPORT_FACTORY_INTERFACE, "messenger.transport_factory"),
        (
            STAMP_HEADER_MAPPER_INTERFACE,
            "messenger.stamp_header_mapper",
        ),
    ] {
        container
            .register_for_autoconfiguration(interface)
            .add_tag(tag, PhpArray::new());
    }

    container.register_attribute_for_autoconfiguration_with_reflector(
        AsMessageHandler::CLASS,
        Arc::new(
            |definition: &Definition, attribute: &AttributeMetadata, reflector: &Reflector| {
                let mut tag_attributes = AsMessageHandler::from_metadata(attribute).object_vars();
                let from_transport = config::get(&tag_attributes, "fromTransport").clone();
                tag_attributes.insert("from_transport", from_transport);
                tag_attributes.remove(&Key::from("fromTransport"));
                if let Reflector::Method { class, method } = reflector {
                    if config::isset(&tag_attributes, "method") {
                        return Err(Error::logic(format!(
                            "AsMessageHandler attribute cannot declare a method on \"{}::{}()\".",
                            class.name, method.name
                        )));
                    }
                    tag_attributes.insert("method", Value::from(method.name.as_str()));
                }
                definition.add_tag("messenger.message_handler", tag_attributes);
                Ok(())
            },
        ),
        AttributeConfiguratorReflector::Typed(vec![
            "ReflectionClass".to_owned(),
            "ReflectionMethod".to_owned(),
        ]),
    );

    container.register_attribute_for_autoconfiguration(
        AsMessageMiddleware::CLASS,
        Arc::new(
            |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                let attribute = AsMessageMiddleware::from_metadata(attribute);
                let mut tag = php_array!["bus" => attribute.bus.as_str()];
                for (name, value) in [("before", attribute.before), ("after", attribute.after)] {
                    if !value.is_null() {
                        tag.insert(name, value);
                    }
                }
                definition.add_tag("messenger.middleware", tag);
                Ok(())
            },
        ),
    );

    container.register_attribute_for_autoconfiguration(
        AS_MESSAGE,
        Arc::new(
            |definition: &Definition, attribute: &AttributeMetadata, _: &Reflector| {
                let argument = |position: i64, name: &str| {
                    attribute_argument(&attribute.arguments, position, name).cloned()
                };
                definition.add_resource_tag(
                    "messenger.message",
                    php_array![
                        "transport" => argument(0, "transport").unwrap_or_default(),
                        "serializedTypeName" => argument(1, "serializedTypeName").unwrap_or_default(),
                        "serializedTypeNameAliases" => argument(2, "serializedTypeNameAliases")
                            .unwrap_or_else(|| Value::Array(PhpArray::new())),
                    ],
                );
                Ok(())
            },
        ),
    );
}

/// An array key as a value.
fn name_value(name: &Key) -> Value {
    name.to_value()
}

/// `['id' => $id]`.
fn middleware(id: &str) -> Value {
    Value::Array(php_array!["id" => id])
}

/// The array of a node's value.
fn node(value: &Value) -> PhpArray {
    value.as_array().cloned().unwrap_or_default()
}

/// `new Reference($id)`.
fn reference(id: impl Into<String>) -> Value {
    Value::from(Reference::new(id.into().as_str()))
}

/// `new Reference('logger', ContainerInterface::IGNORE_ON_INVALID_REFERENCE)`.
fn optional_logger() -> Value {
    Value::from(Reference::with_behavior("logger", InvalidBehavior::Ignore))
}

/// `isset($config['transports'][$name])`.
fn has(transports: &PhpArray, name: &Value) -> bool {
    transports
        .get(&Key::from(config::string(name).as_str()))
        .is_some_and(|transport| !transport.is_null())
}

/// `$config['transports'][$name]['sign'] ?? true`.
fn signs(transports: &PhpArray, name: &Value) -> bool {
    transports
        .get(&Key::from(config::string(name).as_str()))
        .is_none_or(|transport| {
            let sign = config::at(transport, "sign");
            sign.is_null() || sign.is_truthy()
        })
}

/// Whether `value` has environment variables.
fn uses_env(container: &mut ContainerBuilder, value: &Value) -> Result<bool> {
    let mut used_envs = Vec::new();
    container.resolve_env_placeholders(
        value.clone(),
        &EnvFormat::Placeholder,
        Some(&mut used_envs),
    )?;
    Ok(!used_envs.is_empty())
}

/// What the method does after it imported the service files.
pub(super) fn load(
    configuration: &PhpArray,
    has_console: bool,
    c: &mut ContainerBuilder,
) -> Result<()> {
    let classes = Classes(c.class_registry());
    if !classes.interface_exists(DENORMALIZER_INTERFACE) {
        c.remove_definition("serializer.normalizer.flatten_exception");
        c.remove_definition("serializer.normalizer.message_stamp");
    }

    for (id, factory, package) in TRANSPORT_FACTORIES {
        if classes.will_be_available(package, factory, &["symfony/messenger"]) {
            c.get_definition(id)?
                .add_tag("messenger.transport_factory", PhpArray::new());
        }
    }

    if config::truthy(configuration, "stop_worker_on_signals") && has_console {
        let signals = config::get(configuration, "stop_worker_on_signals");
        c.get_definition("console.command.messenger_consume_messages")?
            .replace_argument(8, signals.clone())?;
        c.get_definition("console.command.messenger_failed_messages_retry")?
            .replace_argument(6, signals.clone())?;
    }

    let transports = config::array(configuration, "transports");
    let inbox_names = inbox_transport_names(&transports);
    let default_middleware = default_middleware(configuration, &inbox_names, &classes)?;
    if inbox_names.is_empty() {
        c.remove_definition("messenger.middleware.inbox");
    }

    let deduplication = config::array(configuration, "deduplication");
    if config::truthy(&deduplication, "lock_factory") {
        for id in [
            "messenger.middleware.deduplicate_middleware",
            "messenger.failure.release_deduplication_lock_on_failure_listener",
        ] {
            c.get_definition(id)?
                .replace_argument(
                    0,
                    reference(config::string(config::get(&deduplication, "lock_factory"))),
                )?
                .clear_tag("container.remove_if_missing");
        }
    }

    c.get_definition("messenger.middleware.flow_context")?
        .replace_argument(0, config::get(configuration, "identity_stamps").clone())?;
    if !config::truthy(configuration, "identity_stamps")
        || !classes.will_be_available("symfony/uid", UUID, &["symfony/messenger"])
    {
        c.remove_definition("messenger.message_id_generator");
    }

    register_buses(configuration, &default_middleware, &classes, c)?;
    register_serializers(configuration, transports.is_empty(), c)?;

    let transports = with_outbox_transports(&transports, c)?;
    register_transports(
        configuration,
        transports,
        &inbox_names,
        has_console,
        &classes,
        c,
    )
}

/// `array_keys(array_filter($config['transports'], ...['inbox']['enabled']))`.
fn inbox_transport_names(transports: &PhpArray) -> Vec<Key> {
    transports
        .iter()
        .filter(|(_, transport)| config::at(config::at(transport, "inbox"), "enabled").is_truthy())
        .map(|(name, _)| name.clone())
        .collect()
}

/// `$defaultMiddleware`: what runs before and after a bus's own
/// middleware.
struct DefaultMiddleware {
    before: Vec<Value>,
    after: Vec<&'static str>,
}

fn default_middleware(
    configuration: &PhpArray,
    inbox_names: &[Key],
    classes: &Classes,
) -> Result<DefaultMiddleware> {
    let mut before = vec![
        middleware("add_default_stamps_middleware"),
        middleware("add_bus_name_stamp_middleware"),
    ];
    if config::truthy(configuration, "reject_redelivered_messages") {
        before.push(middleware("reject_redelivered_message_middleware"));
    }
    before.extend(
        [
            "decode_failed_message_middleware",
            "flow_context",
            "dispatch_on_failure",
            "dispatch_after_current_bus",
            "failed_message_processing_middleware",
        ]
        .map(middleware),
    );
    let mut after = vec!["send_message", "chain", "handle_message"];

    // RemoveMissingDependenciesPass drops the middleware again when no
    // default lock factory is registered
    if classes.class_exists(LOCK_FACTORY) {
        before.push(middleware("deduplicate_middleware"));
    }

    if let Some(name) = inbox_names.first() {
        let name = config::key(name);
        if !config::truthy(configuration, "identity_stamps") {
            return Err(Error::logic(format!(
                "Invalid Messenger configuration: the inbox of the \"{name}\" transport records messages by id, enable the \"identity_stamps\" option."
            )));
        }
        if !classes.class_exists(DOCTRINE_INBOX) {
            return Err(Error::logic(format!(
                "The inbox of the \"{name}\" transport cannot be enabled as the Doctrine Messenger bridge is not installed. Try running \"composer require symfony/doctrine-messenger\"."
            )));
        }

        // after the middleware listed by the bus, so that it runs inside
        // the transaction they open, and after send_message, which
        // forwards outbox messages without handling them
        after.insert(1, "inbox");
    }
    Ok(DefaultMiddleware { before, after })
}

/// The middleware of a bus with the default middleware around them.
fn bus_middleware(bus: &PhpArray, default: &DefaultMiddleware) -> Vec<Value> {
    let own: Vec<Value> = config::array(bus, "middleware").values().cloned().collect();
    let options = config::array(bus, "default_middleware");
    if !config::truthy(&options, "enabled") {
        return own;
    }
    let after = default.after.iter().map(|id| {
        let mut item = php_array!["id" => *id];
        match *id {
            "send_message" => {
                let allow = config::get(&options, "allow_no_senders").clone();
                item.insert("arguments", Value::Array(php_array![allow]));
            }
            "handle_message" => {
                let allow = config::get(&options, "allow_no_handlers").clone();
                item.insert("arguments", Value::Array(php_array!["index_1" => allow]));
            }
            _ => {}
        }
        Value::Array(item)
    });
    default
        .before
        .iter()
        .cloned()
        .chain(own)
        .chain(after)
        .collect()
}

fn register_buses(
    configuration: &PhpArray,
    default_middleware: &DefaultMiddleware,
    classes: &Classes,
    c: &mut ContainerBuilder,
) -> Result<()> {
    let buses = config::array(configuration, "buses");
    let mut default_bus = config::get(configuration, "default_bus").clone();
    if default_bus.is_null() && buses.len() == 1 {
        default_bus = buses.keys().next().map_or_default(name_value);
    }
    let debug = c.get_parameter("kernel.debug")?.is_truthy();

    for (bus_name, bus) in buses.iter() {
        let bus_id = config::key(bus_name);
        let bus = node(bus);
        let mut middleware_list = bus_middleware(&bus, default_middleware);

        for item in &mut middleware_list {
            let Value::Array(item) = item else { continue };
            let id = config::string(config::get(item, "id"));
            if matches!(
                id.as_str(),
                "validation" | "messenger.middleware.validation"
            ) && !classes.interface_exists(VALIDATOR_INTERFACE)
            {
                return Err(Error::logic(
                    "The Validation middleware is only available when the Validator component is installed. Try running \"composer require symfony/validator\".",
                ));
            }

            // argument to add_bus_name_stamp_middleware
            if id == "add_bus_name_stamp_middleware" {
                item.insert("arguments", Value::Array(php_array![name_value(bus_name)]));
            }

            if id == "doctrine_open_transaction_logger" {
                let first = config::array(item, "arguments").get(&Key::Int(0)).cloned();
                if let Some(first) = first.filter(|first| !first.is_null()) {
                    item.insert(
                        "arguments",
                        Value::Array(php_array!["$entityManagerName" => first]),
                    );
                }
            }
        }

        // RemoveMissingDependenciesPass drops the middleware again when no
        // stopwatch is registered
        if debug && classes.class_exists(STOPWATCH) {
            middleware_list.insert(
                0,
                Value::Array(php_array![
                    "id" => "traceable",
                    "arguments" => php_array![name_value(bus_name)],
                ]),
            );
        }

        c.set_parameter(
            &format!("{bus_id}.middleware"),
            Value::Array(PhpArray::list(middleware_list)),
        )?;
        let bus_definition = c.register(&bus_id, Some(MESSAGE_BUS))?;
        bus_definition
            .add_argument(PhpArray::new())
            .add_tag("messenger.bus", PhpArray::new());

        let messages = config::array(&bus, "messages");
        for r#type in messages.values().map(config::string) {
            if !classes.class_exists(&r#type) && !classes.interface_exists(&r#type) {
                return Err(Error::logic(format!(
                    "Invalid Messenger configuration: the class or interface \"{type}\" listed in the \"messages\" of the \"{bus_id}\" bus does not exist."
                )));
            }
        }
        if !messages.is_empty() {
            bus_definition.set_argument("$messageTypes", messages);
        }

        if config::truthy(&bus, "unwrap_exceptions") {
            bus_definition.set_argument("$unwrapExceptions", true);
        }

        if matches!(&default_bus, Value::String(_) | Value::Int(_))
            && config::string(&default_bus) == bus_id
        {
            let _ = c
                .set_alias("messenger.default_bus", bus_id.as_str())?
                .set_public(true);
            let _ = c.set_alias(MESSAGE_BUS_INTERFACE, bus_id.as_str())?;
        } else {
            let _ = c.register_alias_for_argument(&bus_id, MESSAGE_BUS_INTERFACE, None, None)?;
        }
    }
    Ok(())
}

fn register_serializers(
    configuration: &PhpArray,
    without_transports: bool,
    c: &mut ContainerBuilder,
) -> Result<()> {
    let serializer = config::array(configuration, "serializer");
    if without_transports {
        for id in [
            "messenger.transport.symfony_serializer",
            "messenger.transport.interop_serializer",
            "messenger.stamp_header_mapper.identity",
            "messenger.transport.amqp.factory",
            "messenger.transport.redis.factory",
            "messenger.transport.sqs.factory",
            "messenger.transport.beanstalkd.factory",
            "messenger.transport.mongodb.factory",
        ] {
            c.remove_definition(id);
        }
        c.remove_alias(SERIALIZER_INTERFACE);
    } else {
        let symfony_serializer = config::array(&serializer, "symfony_serializer");
        let service = config::opt_string(&symfony_serializer, "service")
            .unwrap_or_else(|| "serializer".to_owned());
        c.get_definition("messenger.transport.symfony_serializer")?
            .replace_argument(0, reference(service))?
            .replace_argument(1, config::get(&symfony_serializer, "format").clone())?
            .replace_argument(2, config::get(&symfony_serializer, "context").clone())?;
        let _ = c.set_alias(
            "messenger.default_serializer",
            config::string(config::get(&serializer, "default_serializer")).as_str(),
        )?;
    }

    if config::truthy(&serializer, "signing_secret") {
        for id in [
            "messenger.signing_serializer",
            ".messenger.signing_serializer.message_types",
        ] {
            c.get_definition(id)?
                .replace_argument(1, config::get(&serializer, "signing_secret").clone())?;
        }
    }
    Ok(())
}

/// The transports, with one more for each `outbox` that is a DSN.
fn with_outbox_transports(transports: &PhpArray, c: &mut ContainerBuilder) -> Result<PhpArray> {
    let mut all = transports.clone();
    for (key, transport) in transports.iter() {
        let transport = node(transport);
        let outbox = config::get(&transport, "outbox");
        if !outbox.is_truthy() || has(transports, outbox) {
            continue;
        }

        let name = config::key(key);
        let outbox_string = config::string(outbox);
        if !uses_env(c, outbox)? && !outbox_string.contains(':') {
            return Err(Error::logic(format!(
                "Invalid Messenger configuration: the outbox \"{outbox_string}\" of the \"{name}\" transport is neither a configured transport nor a DSN."
            )));
        }

        let outbox_name = format!("{name}.outbox");
        if transports.contains_key(&Key::from(outbox_name.as_str())) {
            return Err(Error::logic(format!(
                "Invalid Messenger configuration: the outbox DSN of the \"{name}\" transport cannot create the \"{outbox_name}\" transport, which is configured already."
            )));
        }

        // the outbox signs, retries and sends failed messages like the
        // transport it serves, but it uses the default serializer because
        // the serializer of that transport could drop the stamps that the
        // outbox needs
        let option = |name: &str| config::get(&transport, name).clone();
        all.insert(
            outbox_name.as_str(),
            Value::Array(php_array![
                "dsn" => outbox.clone(),
                "serializer" => Value::Null,
                "sign" => option("sign"),
                "options" => PhpArray::new(),
                "failure_transport" => option("failure_transport"),
                "outbox" => Value::Null,
                "inbox" => php_array!["enabled" => false],
                "retry_strategy" => option("retry_strategy"),
                "cooldown_strategy" => php_array!["enabled" => false],
                "rate_limiter" => Value::Null,
                "priority" => 0,
            ]),
        );
        if let Some(Value::Array(transport)) = all.get_mut(key) {
            transport.insert("outbox", Value::from(outbox_name.as_str()));
        }
    }
    Ok(all)
}

/// The failure transports: their names, and the one of each transport.
struct FailureTransports {
    names: Vec<Value>,
    by_name: PhpArray,
}

/// Reads the failure transports; `messenger.transport.$name` as the
/// failure transport of a transport is `$name`.
fn failure_transports(
    global: &Value,
    transports: &mut PhpArray,
    c: &mut ContainerBuilder,
) -> Result<FailureTransports> {
    let mut names = Vec::new();
    if global.is_truthy() {
        let name = config::string(global);
        if !has(transports, global) {
            return Err(Error::logic(format!(
                "Invalid Messenger configuration: the failure transport \"{name}\" is not a valid transport or service id."
            )));
        }

        let _ = c.set_alias(
            "messenger.failure_transports.default",
            format!("messenger.transport.{name}").as_str(),
        )?;
        names.push(global.clone());
    }

    let mut by_name = PhpArray::new();
    let given = transports.clone();
    for (name, transport) in given.iter() {
        let mut failure_transport = config::at(transport, "failure_transport").clone();
        if failure_transport.is_truthy() {
            let id = config::string(&failure_transport);
            if let Some(short) = id.strip_prefix("messenger.transport.")
                && has(&given, &Value::from(short))
            {
                failure_transport = Value::from(short);
                if let Some(Value::Array(transport)) = transports.get_mut(name) {
                    transport.insert("failure_transport", failure_transport.clone());
                }
            }
            names.push(failure_transport.clone());
            by_name.insert(name.clone(), failure_transport);
        } else if global.is_truthy() {
            by_name.insert(name.clone(), global.clone());
        }
    }
    Ok(FailureTransports { names, by_name })
}

/// A transport that signs every message refuses the messages signed as
/// unverified, unless it is a failure transport: its failure transport
/// and its outbox must sign every message too, or the messages they hand
/// back would not be verified anymore.
fn check_signing(global_failure_transport: &Value, transports: &PhpArray) -> Result<()> {
    for (key, transport) in transports.iter() {
        if !config::at(transport, "sign").is_truthy() {
            continue;
        }
        let name = config::key(key);
        let failure_transport = match config::at(transport, "failure_transport") {
            Value::Null => global_failure_transport,
            given => given,
        };
        if !failure_transport.is_null()
            && config::string(failure_transport) != name
            && !signs(transports, failure_transport)
        {
            return Err(Error::logic(format!(
                "Invalid Messenger configuration: the \"{name}\" transport signs every message, so its failure transport \"{}\" must sign every message too.",
                config::string(failure_transport)
            )));
        }
        let outbox = config::at(transport, "outbox");
        if !outbox.is_null() && !signs(transports, outbox) {
            return Err(Error::logic(format!(
                "Invalid Messenger configuration: the \"{name}\" transport signs every message, so its outbox \"{}\" must sign every message too.",
                config::string(outbox)
            )));
        }
    }
    Ok(())
}

/// The references that the transports' definitions give to the locators.
#[derive(Default)]
struct TransportReferences {
    serializers: PhpArray,
    retry: PhpArray,
    cooldown: PhpArray,
    rate_limiters: PhpArray,
}

/// The serializer of a transport: the signing serializer, in the claim
/// check one when the transport has a claim check.
fn register_transport_serializer(
    name: &Key,
    transport: &PhpArray,
    is_failure_transport: bool,
    c: &mut ContainerBuilder,
) -> Result<String> {
    let serializer_id = config::opt_string(transport, "serializer")
        .unwrap_or_else(|| "messenger.default_serializer".to_owned());
    let name = config::key(name);
    let signing_serializer = if config::truthy(transport, "sign") {
        let serializer = Definition::child("messenger.signing_serializer");
        serializer.replace_argument(0, reference(serializer_id))?;
        if is_failure_transport {
            serializer.replace_argument(3, true)?;
        }
        serializer
    } else {
        // MessengerPass replaces this serializer with the inner one when
        // no message type requires a signature
        let serializer = Definition::child(".messenger.signing_serializer.message_types");
        serializer.replace_argument(0, reference(serializer_id))?;
        serializer
    };
    let id = format!(".messenger.transport.{name}.signing_serializer");
    c.set_definition(&id, signing_serializer)?;

    // the claim check wraps the signing serializer, so that the signature
    // covers the claimed envelope and not only its reference
    let claim_check = config::array(transport, "claim_check");
    if claim_check.is_empty() {
        return Ok(id);
    }
    let claim_check_id = format!(".messenger.transport.{name}.claim_check_serializer");
    c.set_definition(
        &claim_check_id,
        Definition::new(
            Some(CLAIM_CHECK_SERIALIZER),
            php_array![
                reference(id),
                reference(config::string(config::get(&claim_check, "cache_pool"))),
                config::get(&claim_check, "max_size").clone(),
            ],
        ),
    )?;
    Ok(claim_check_id)
}

/// The retry strategy of a transport.
fn register_retry_strategy(
    name: &str,
    strategy: &PhpArray,
    c: &mut ContainerBuilder,
) -> Result<Value> {
    if let Some(service) = config::opt_string(strategy, "service") {
        return Ok(reference(service));
    }
    let id = format!("messenger.retry.multiplier_retry_strategy.{name}");
    let definition = Definition::child("messenger.retry.abstract_multiplier_retry_strategy");
    for (index, option) in (0..).zip(["max_retries", "delay", "multiplier", "max_delay", "jitter"])
    {
        definition.replace_argument(index, config::get(strategy, option).clone())?;
    }
    c.set_definition(&id, definition)?;
    Ok(reference(id))
}

/// The cooldown strategy of a transport.
fn register_cooldown_strategy(
    name: &str,
    strategy: &PhpArray,
    c: &mut ContainerBuilder,
) -> Result<Value> {
    if let Some(service) = config::opt_string(strategy, "service") {
        return Ok(reference(service));
    }
    // not a child definition: it would not inherit the tag that sets the
    // channel of the logger
    let option = |name: &str| config::get(strategy, name).clone();
    let definition = Definition::new(
        Some(MULTIPLIER_COOLDOWN_STRATEGY),
        php_array![
            option("failure_threshold"),
            option("delay"),
            option("multiplier"),
            option("max_delay"),
            option("jitter"),
            optional_logger(),
        ],
    );
    definition.add_tag("monolog.logger", php_array!["channel" => "messenger"]);
    let id = format!("messenger.cooldown.multiplier_cooldown_strategy.{name}");
    c.set_definition(&id, definition)?;
    Ok(reference(id))
}

/// The service of a transport and of its serializer and strategies.
fn register_transport(
    key: &Key,
    transport: &PhpArray,
    failure_transports: &[Value],
    classes: &Classes,
    references: &mut TransportReferences,
    c: &mut ContainerBuilder,
) -> Result<String> {
    let name = config::key(key);
    // in_array($name, $failureTransports, true)
    let is_failure_transport = failure_transports.contains(&name_value(key));
    let mut tags = php_array![
        "alias" => name_value(key),
        "is_failure_transport" => is_failure_transport,
        "priority" => config::get(transport, "priority").clone(),
    ];
    if config::truthy(transport, "sign") {
        // MessengerPass reads this attribute to find the transports that
        // can receive the messages of handlers that require a signature
        tags.insert("sign", Value::Bool(true));
    }
    let serializer_id = register_transport_serializer(key, transport, is_failure_transport, c)?;
    references
        .serializers
        .insert(key.clone(), reference(serializer_id.as_str()));

    let dsn = config::get(transport, "dsn");
    let dsn_string = config::string(dsn);
    if dsn_string.starts_with("sync://") {
        tags.insert("is_consumable", Value::Bool(false));
    }

    let mut options = config::array(transport, "options");
    options.union(&php_array!["transport_name" => name_value(key)]);
    let definition = Definition::new(
        Some(TRANSPORT_INTERFACE),
        php_array![dsn.clone(), options, reference(serializer_id)],
    );
    definition
        .set_factory(php_array![
            reference("messenger.transport_factory"),
            "createTransport"
        ])
        .add_tag("messenger.receiver", tags)
        .add_tag(
            "kernel.reset",
            php_array!["method" => "close", "on_invalid" => "ignore", "on_shutdown" => "only"],
        );
    // the test environment can also use an env var to select an in-memory
    // transport
    if uses_env(c, dsn)? || dsn_string.starts_with("in-memory://") {
        definition.add_tag("kernel.test_state", php_array!["keep" => true]);
    }
    let transport_id = format!("messenger.transport.{name}");
    c.set_definition(&transport_id, definition)?;

    let retry = register_retry_strategy(&name, &config::array(transport, "retry_strategy"), c)?;
    references.retry.insert(key.clone(), retry);

    let cooldown = config::array(transport, "cooldown_strategy");
    if config::truthy(&cooldown, "enabled") {
        let cooldown = register_cooldown_strategy(&name, &cooldown, c)?;
        references.cooldown.insert(key.clone(), cooldown);
    }

    if config::truthy(transport, "rate_limiter") {
        if !classes.interface_exists(LIMITER_INTERFACE) {
            return Err(Error::logic(
                "Rate limiter cannot be used within Messenger as the RateLimiter component is not installed. Try running \"composer require symfony/rate-limiter\".",
            ));
        }

        let limiter = config::string(config::get(transport, "rate_limiter"));
        references
            .rate_limiters
            .insert(key.clone(), reference(format!("limiter.{limiter}")));
    }
    Ok(transport_id)
}

/// The senders by transport name, then by service id; a transport with an
/// outbox is reached through its `OutboxSender`.
fn sender_references(
    global_failure_transport: &Value,
    transports: &PhpArray,
    sender_aliases: &PhpArray,
    c: &mut ContainerBuilder,
) -> Result<PhpArray> {
    let mut references = PhpArray::new();
    for (alias, id) in sender_aliases.iter() {
        references.insert(alias.clone(), reference(config::string(id)));
    }
    for id in sender_aliases.values().map(config::string) {
        references.insert(id.as_str(), reference(id.as_str()));
    }

    let id_of = |name: &Key| sender_aliases.get(name).map_or_default(config::string);
    for (key, transport) in transports.iter() {
        let failure_transport = config::at(transport, "failure_transport");
        if failure_transport.is_truthy() {
            let failure_transport = config::string(failure_transport);
            if !references.contains_key(&Key::from(failure_transport.as_str())) {
                return Err(Error::logic(format!(
                    "Invalid Messenger configuration: the failure transport \"{failure_transport}\" is not a valid transport or service id."
                )));
            }
        }

        let outbox = config::at(transport, "outbox");
        if outbox.is_truthy() {
            let name = config::key(key);
            let outbox_key = Key::from(config::string(outbox).as_str());
            if outbox_key == *key {
                return Err(Error::logic(format!(
                    "Invalid Messenger configuration: the \"{name}\" transport cannot be its own outbox."
                )));
            }

            let id = id_of(key);
            let failure_transport = match transports
                .get(&outbox_key)
                .map(|outbox| config::at(outbox, "failure_transport"))
            {
                None | Some(Value::Null) => global_failure_transport.clone(),
                Some(given) => given.clone(),
            };
            let outbox_sender_id = format!(".messenger.transport.{name}.outbox_sender");
            c.set_definition(
                &outbox_sender_id,
                Definition::new(
                    Some(OUTBOX_SENDER),
                    php_array![
                        reference(id.as_str()),
                        reference(id_of(&outbox_key)),
                        name_value(key),
                        outbox.clone(),
                        failure_transport,
                    ],
                ),
            )?;
            references.insert(key.clone(), reference(outbox_sender_id.as_str()));
            references.insert(id.as_str(), reference(outbox_sender_id));
        }
    }
    Ok(references)
}

/// The routing, checked against the classes and the senders.
fn message_to_senders_mapping(
    routing: &PhpArray,
    senders: &PhpArray,
    classes: &Classes,
) -> Result<PhpArray> {
    let mut mapping = PhpArray::new();
    for (key, message_senders) in routing.iter() {
        let message = config::key(key);
        if message != "*"
            && !classes.class_exists(&message)
            && !classes.interface_exists(&message)
            && !is_namespace_wildcard(&key.bytes())
        {
            if message.contains('*') {
                return Err(Error::logic(format!(
                    "Invalid Messenger routing configuration: invalid namespace \"{message}\" wildcard."
                )));
            }

            return Err(Error::logic(format!(
                "Invalid Messenger routing configuration: class or interface \"{message}\" not found."
            )));
        }

        // make sure senderAliases contains all senders
        for sender in node(message_senders).values().map(config::string) {
            if !senders.contains_key(&Key::from(sender.as_str())) {
                return Err(Error::logic(format!(
                    "Invalid Messenger routing configuration: the \"{message}\" class is being routed to a sender called \"{sender}\". This is not a valid transport or service id."
                )));
            }
        }

        mapping.insert(
            Key::from(message.trim_start_matches('\\')),
            message_senders.clone(),
        );
    }
    Ok(mapping)
}

fn register_transports(
    configuration: &PhpArray,
    mut transports: PhpArray,
    inbox_names: &[Key],
    has_console: bool,
    classes: &Classes,
    c: &mut ContainerBuilder,
) -> Result<()> {
    let global = config::get(configuration, "failure_transport");
    let failure = failure_transports(global, &mut transports, c)?;
    let failure_transport_names =
        config::unique_values(&PhpArray::list(failure.names.iter().cloned()));
    let failure_transport_names = PhpArray::list(failure_transport_names.values().cloned());

    c.get_definition("messenger.middleware.failed_message_processing_middleware")?
        .replace_argument(0, failure_transport_names.clone())?;
    c.get_definition("messenger.middleware.decode_failed_message_middleware")?
        .replace_argument(1, failure_transport_names.clone())?;

    check_signing(global, &transports)?;

    let mut sender_aliases = PhpArray::new();
    let mut references = TransportReferences::default();
    for (name, transport) in transports.iter() {
        let transport_id = register_transport(
            name,
            &node(transport),
            &failure.names,
            classes,
            &mut references,
            c,
        )?;
        sender_aliases.insert(name.clone(), Value::from(transport_id.as_str()));
    }

    c.get_definition("messenger.transport.serializer_locator")?
        .replace_argument(0, references.serializers)?;

    let senders = sender_references(global, &transports, &sender_aliases, c)?;

    let failure_transport_references: PhpArray = failure
        .by_name
        .iter()
        .map(|(name, failure_transport)| {
            let key = Key::from(config::string(failure_transport).as_str());
            (name.clone(), senders.get(&key).cloned().unwrap_or_default())
        })
        .collect();

    let mapping =
        message_to_senders_mapping(&config::array(configuration, "routing"), &senders, classes)?;
    let senders_locator = ServiceLocatorTagPass::register(c, &senders, None)?;

    c.get_definition("messenger.senders_locator")?
        .replace_argument(0, mapping)?
        .replace_argument(1, senders_locator.clone())?;
    c.get_definition("messenger.retry.send_failed_message_for_retry_listener")?
        .replace_argument(0, senders_locator)?;
    c.get_definition("messenger.retry_strategy_locator")?
        .replace_argument(0, references.retry)?;
    c.get_definition("messenger.cooldown_strategy_locator")?
        .replace_argument(0, references.cooldown)?;

    let failure_transports_locator =
        ServiceLocatorTagPass::register(c, &failure_transport_references, None)?;
    c.get_definition("messenger.transport.sync.factory")?
        .replace_argument(2, failure_transports_locator.clone())?;

    if references.rate_limiters.is_empty() {
        c.remove_definition("messenger.rate_limiter_locator");
    } else {
        c.get_definition("messenger.rate_limiter_locator")?
            .replace_argument(0, references.rate_limiters)?;
    }

    let failed_commands = [
        "console.command.messenger_failed_messages_retry",
        "console.command.messenger_failed_messages_show",
        "console.command.messenger_failed_messages_remove",
    ];
    if failure.names.is_empty() {
        c.remove_definition("messenger.failed_message_repository");
        c.remove_alias(FAILED_MESSAGE_REPOSITORY);
        c.remove_definition("messenger.failure.send_failed_message_to_failure_transport_listener");
        for id in failed_commands {
            c.remove_definition(id);
        }
    } else {
        if has_console {
            for id in failed_commands {
                c.get_definition(id)?.replace_argument(0, global.clone())?;
            }
        }
        c.get_definition("messenger.failed_message_repository")?
            .replace_argument(1, global.clone())?;
        c.get_definition("messenger.failure.send_failed_message_to_failure_transport_listener")?
            .replace_argument(0, failure_transports_locator)?
            .replace_argument(2, failure.by_name)?;
    }

    register_inboxes(
        inbox_names,
        &transports,
        failure_transport_names,
        classes,
        c,
    )
}

/// The inboxes and their middleware.
fn register_inboxes(
    names: &[Key],
    transports: &PhpArray,
    failure_transport_names: PhpArray,
    classes: &Classes,
    c: &mut ContainerBuilder,
) -> Result<()> {
    if names.is_empty() {
        return Ok(());
    }

    let mut references = PhpArray::new();
    for key in names {
        let transport = transports.get(key).cloned().unwrap_or_default();
        let inbox = config::array(&node(&transport), "inbox");
        let connection = config::opt_string(&inbox, "connection").map_or_else(
            || "database_connection".to_owned(),
            |connection| format!("doctrine.dbal.{connection}_connection"),
        );
        let id = format!(".messenger.transport.{}.inbox", config::key(key));
        c.set_definition(
            &id,
            Definition::new(
                Some(DOCTRINE_INBOX),
                php_array![
                    reference(connection),
                    config::get(&inbox, "table_name").clone(),
                    config::get(&inbox, "retention").clone(),
                ],
            ),
        )?;
        references.insert(key.clone(), reference(id));
    }

    let locator = ServiceLocatorTagPass::register(c, &references, None)?;
    c.get_definition("messenger.middleware.inbox")?
        .replace_argument(0, locator.clone())?
        .replace_argument(1, failure_transport_names)?;
    c.get_definition("messenger.middleware.dispatch_after_current_bus")?
        .set_arguments(php_array![
            reference("messenger.senders_locator"),
            reference("messenger.middleware.inbox"),
        ]);
    if c.has_definition("console.command.messenger_setup_transports") {
        c.get_definition("console.command.messenger_setup_transports")?
            .set_argument(2, locator);
    }

    // DoctrineBundle registers the schema listener of the Doctrine
    // transport, and knows nothing of this table
    if classes.class_exists(MESSENGER_INBOX_DOCTRINE_SCHEMA_LISTENER) {
        let inboxes = PhpArray::list(references.values().cloned());
        c.register(
            "messenger.inbox.doctrine_schema_listener",
            Some(MESSENGER_INBOX_DOCTRINE_SCHEMA_LISTENER),
        )?
        .set_arguments(php_array![IteratorArgument::new(inboxes)])
        .add_tag(
            "doctrine.event_listener",
            php_array!["event" => "postGenerateSchema"],
        );
    }
    Ok(())
}
