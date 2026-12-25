//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension.php:
//! `registerSchedulerConfiguration()` and `registerMessengerConfiguration()`.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/FrameworkExtension.php

use php_value::array::Key;
use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::compiler::ServiceLocatorTagPass;
use symfony_dependency_injection::{Definition, Error, Reference, Result};

use super::php::{array, get, string, truthy, unique_values};
use super::{Ctx, FrameworkExtension};

const SCHEDULER_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Scheduler\\Messenger\\SchedulerTransportFactory";
const MESSAGE_BUS_INTERFACE: &str = "Symfony\\Component\\Messenger\\MessageBusInterface";
const MESSAGE_BUS: &str = "Symfony\\Component\\Messenger\\MessageBus";
const DENORMALIZER_INTERFACE: &str =
    "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface";
const DECODE_FAILED_MESSAGE_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\DecodeFailedMessageMiddleware";
const RELEASE_DEDUPLICATION_LOCK_ON_FAILURE_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\ReleaseDeduplicationLockOnFailureListener";
const LOCK_FACTORY: &str = "Symfony\\Component\\Lock\\LockFactory";
const STOPWATCH: &str = "Symfony\\Component\\Stopwatch\\Stopwatch";
const SERIALIZER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\SerializerInterface";
const TRANSPORT_INTERFACE: &str = "Symfony\\Component\\Messenger\\Transport\\TransportInterface";
const LIMITER_INTERFACE: &str = "Symfony\\Component\\RateLimiter\\LimiterInterface";

/// The transport bridges whose factories are tagged when installed:
/// `[service id, factory class]`.
const TRANSPORT_FACTORIES: &[(&str, &str, &str)] = &[
    (
        "messenger.transport.amqp.factory",
        "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpTransportFactory",
        "symfony/amqp-messenger",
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
];

/// `/^(?:[a-zA-Z_\x7f-\xff][a-zA-Z0-9_\x7f-\xff]*+\\)++\*$/`: a namespace
/// wildcard.
/// `messenger.transport.$name` as a transport's failure transport, when
/// `$name` is a configured transport, is that name.
fn name_failure_transports(transports: &PhpArray) -> PhpArray {
    let mut named = transports.clone();
    for (key, transport) in transports.iter() {
        let failure_transport = transport.as_array().map(|t| get(t, "failure_transport"));
        if let Some(Value::String(id)) = failure_transport
            && let Some(name) = id.as_bytes().strip_prefix(b"messenger.transport.")
            && transports
                .get(&Key::from_bytes(name))
                .is_some_and(|t| !t.is_null())
            && let Some(Value::Array(transport)) = named.get_mut(key)
        {
            transport.insert("failure_transport", Value::string(name.to_vec()));
        }
    }
    named
}

const NAMESPACE_WILDCARD: &[u8] = b"/^(?:[a-zA-Z_\\x7f-\\xff][a-zA-Z0-9_\\x7f-\\xff]*+\\\\)++\\*$/";

/// An array key as a string.
fn key(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `['id' => $id]`.
fn middleware(id: &str) -> Value {
    Value::Array(php_array!["id" => id])
}

/// `$value ?? $default`.
fn or(value: &Value, default: Value) -> Value {
    match value {
        Value::Null => default,
        other => other.clone(),
    }
}

impl FrameworkExtension {
    /// `registerSchedulerConfiguration($container, $loader)`.
    pub(super) fn register_scheduler_configuration(ctx: &Ctx) -> Result<()> {
        if !ctx.classes.class_exists(SCHEDULER_TRANSPORT_FACTORY) {
            return Err(Error::logic(
                "Scheduler support cannot be enabled as the Scheduler component is not installed. Try running \"composer require symfony/scheduler\".",
            ));
        }

        ctx.load("scheduler.php")?;

        if !Self::has_console(ctx) {
            ctx.c().remove_definition("console.command.scheduler_debug");
        }
        Ok(())
    }

    /// `registerMessengerConfiguration($config, $container, $loader, $validationEnabled, $lockEnabled)`.
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's $validationEnabled and $lockEnabled"
    )]
    pub(super) fn register_messenger_configuration(
        config: &PhpArray,
        ctx: &Ctx,
        validation_enabled: bool,
        lock_enabled: bool,
    ) -> Result<()> {
        let classes = &ctx.classes;
        if !classes.interface_exists(MESSAGE_BUS_INTERFACE) {
            return Err(Error::logic(
                "Messenger support cannot be enabled as the Messenger component is not installed. Try running \"composer require symfony/messenger\".",
            ));
        }

        let has_console = Self::has_console(ctx);
        if !has_console {
            ctx.c().remove_definition("console.command.messenger_stats");
        }

        ctx.load("messenger.php")?;

        let mut c = ctx.c();
        if !classes.interface_exists(DENORMALIZER_INTERFACE) {
            c.remove_definition("serializer.normalizer.flatten_exception");
        }

        for (id, factory, package) in TRANSPORT_FACTORIES {
            if classes.will_be_available(
                package,
                factory,
                &["symfony/framework-bundle", "symfony/messenger"],
            ) {
                c.get_definition(id)?
                    .add_tag("messenger.transport_factory", PhpArray::new());
            }
        }

        if truthy(config, "stop_worker_on_signals") && has_console {
            let signals = get(config, "stop_worker_on_signals").clone();
            c.get_definition("console.command.messenger_consume_messages")?
                .replace_argument(8, signals.clone())?;
            c.get_definition("console.command.messenger_failed_messages_retry")?
                .replace_argument(6, signals)?;
        }

        let buses = array(config, "buses");
        let mut default_bus = get(config, "default_bus").clone();
        if default_bus.is_null() && buses.len() == 1 {
            default_bus = buses
                .keys()
                .next()
                .map_or(Value::Null, |k| Value::from(key(k).as_str()));
        }

        let mut before = vec![
            middleware("add_default_stamps_middleware"),
            middleware("add_bus_name_stamp_middleware"),
            middleware("reject_redelivered_message_middleware"),
            middleware("dispatch_after_current_bus"),
        ];
        if classes.class_exists(DECODE_FAILED_MESSAGE_MIDDLEWARE) {
            before.push(middleware("decode_failed_message_middleware"));
        }
        before.push(middleware("failed_message_processing_middleware"));

        if lock_enabled && classes.class_exists(LOCK_FACTORY) {
            before.push(middleware("deduplicate_middleware"));
        } else {
            c.remove_definition("messenger.middleware.deduplicate_middleware");
            c.remove_definition("messenger.failure.release_deduplication_lock_on_failure_listener");
        }
        if !classes.class_exists(RELEASE_DEDUPLICATION_LOCK_ON_FAILURE_LISTENER) {
            c.remove_definition("messenger.failure.release_deduplication_lock_on_failure_listener");
        }

        let debug = c.get_parameter("kernel.debug")?.is_truthy();
        for (bus_id, bus) in buses.iter() {
            let bus_id = key(bus_id);
            let bus = bus.as_array().cloned().unwrap_or_default();
            let mut middleware_list: Vec<Value> =
                array(&bus, "middleware").values().cloned().collect();

            let default_middleware = array(&bus, "default_middleware");
            if truthy(&default_middleware, "enabled") {
                let after = [
                    Value::Array(php_array![
                        "id" => "send_message",
                        "arguments" => php_array![get(&default_middleware, "allow_no_senders").clone()],
                    ]),
                    Value::Array(php_array![
                        "id" => "handle_message",
                        "arguments" => php_array!["index_1" => get(&default_middleware, "allow_no_handlers").clone()],
                    ]),
                ];

                middleware_list = before
                    .iter()
                    .cloned()
                    .chain(middleware_list)
                    .chain(after)
                    .collect();
            }

            for item in &mut middleware_list {
                let Value::Array(item) = item else { continue };
                let id = get(item, "id").clone();
                let id_is =
                    |name: &str| matches!(&id, Value::String(s) if s.as_bytes() == name.as_bytes());
                if !validation_enabled
                    && (id_is("validation") || id_is("messenger.middleware.validation"))
                {
                    return Err(Error::logic(
                        "The Validation middleware is only available when the Validator component is installed and enabled. Try running \"composer require symfony/validator\".",
                    ));
                }

                // argument to add_bus_name_stamp_middleware
                if id_is("add_bus_name_stamp_middleware") {
                    item.insert("arguments", Value::Array(php_array![bus_id.as_str()]));
                }

                if id_is("doctrine_open_transaction_logger") {
                    let first = array(item, "arguments").get(&Key::Int(0)).cloned();
                    if let Some(first) = first.filter(|f| !f.is_null()) {
                        item.insert(
                            "arguments",
                            Value::Array(php_array!["$entityManagerName" => first]),
                        );
                    }
                }
            }

            if debug && classes.class_exists(STOPWATCH) {
                middleware_list.insert(
                    0,
                    Value::Array(php_array![
                        "id" => "traceable",
                        "arguments" => php_array![bus_id.as_str()],
                    ]),
                );
            }

            c.set_parameter(
                &format!("{bus_id}.middleware"),
                Value::Array(PhpArray::list(middleware_list)),
            )?;
            c.register(&bus_id, Some(MESSAGE_BUS))?
                .add_argument(PhpArray::new())
                .add_tag("messenger.bus", PhpArray::new());

            if matches!(&default_bus, Value::String(s) if s.as_bytes() == bus_id.as_bytes()) {
                c.set_alias("messenger.default_bus", bus_id.as_str())?
                    .set_public(true);
                c.set_alias(MESSAGE_BUS_INTERFACE, bus_id.as_str())?;
            } else {
                c.register_alias_for_argument(&bus_id, MESSAGE_BUS_INTERFACE, None, None)?;
            }
        }

        let transports = array(config, "transports");
        let serializer = array(config, "serializer");
        if transports.is_empty() {
            for id in [
                "messenger.transport.symfony_serializer",
                "messenger.transport.amqp.factory",
                "messenger.transport.redis.factory",
                "messenger.transport.sqs.factory",
                "messenger.transport.beanstalkd.factory",
            ] {
                c.remove_definition(id);
            }
            c.remove_alias(SERIALIZER_INTERFACE);
        } else {
            let symfony_serializer = array(&serializer, "symfony_serializer");
            c.get_definition("messenger.transport.symfony_serializer")?
                .replace_argument(1, get(&symfony_serializer, "format").clone())?
                .replace_argument(2, get(&symfony_serializer, "context").clone())?;
            c.set_alias(
                "messenger.default_serializer",
                string(get(&serializer, "default_serializer")).as_str(),
            )?;
        }

        let failure_transport = get(config, "failure_transport").clone();
        let mut failure_transports: Vec<Value> = Vec::new();
        if failure_transport.is_truthy() {
            if !transports.contains_key(&Key::from(string(&failure_transport).as_str())) {
                return Err(Error::logic(format!(
                    "Invalid Messenger configuration: the failure transport \"{}\" is not a valid transport or service id.",
                    string(&failure_transport)
                )));
            }

            c.set_alias(
                "messenger.failure_transports.default",
                format!("messenger.transport.{}", string(&failure_transport)).as_str(),
            )?;
            failure_transports.push(failure_transport.clone());
        }

        let transports = &name_failure_transports(&transports);
        let mut failure_transports_by_name = PhpArray::new();
        for (name, transport) in transports.iter() {
            let transport = transport.as_array().cloned().unwrap_or_default();
            if truthy(&transport, "failure_transport") {
                let failure_transport = get(&transport, "failure_transport").clone();
                failure_transports.push(failure_transport.clone());
                failure_transports_by_name.insert(name.clone(), failure_transport);
            } else if failure_transport.is_truthy() {
                failure_transports_by_name.insert(name.clone(), failure_transport.clone());
            }
        }

        let mut sender_aliases: Vec<(Key, String)> = Vec::new();
        let mut transport_retry_references = PhpArray::new();
        let mut transport_rate_limiter_references = PhpArray::new();
        let mut serializer_references_by_transport = PhpArray::new();
        let mut serializer_ids = PhpArray::new();
        for (name, transport) in transports.iter() {
            let transport = transport.as_array().cloned().unwrap_or_default();
            let name_string = key(name);
            let serializer_id = string(&or(
                get(&transport, "serializer"),
                Value::from("messenger.default_serializer"),
            ));
            // in_array($name, $failureTransports, true)
            let name_value = match name {
                Key::Int(i) => Value::Int(*i),
                Key::Str(s) => Value::String(s.clone()),
            };
            let mut tags = php_array![
                "alias" => name_value.clone(),
                "is_failure_transport" => failure_transports.contains(&name_value),
            ];
            serializer_references_by_transport.insert(
                name.clone(),
                Value::from(Reference::new(serializer_id.as_str())),
            );
            let dsn = string(get(&transport, "dsn"));
            if dsn.starts_with("sync://") {
                tags.insert("is_consumable", Value::Bool(false));
            }
            let mut options = array(&transport, "options");
            options.union(&php_array!["transport_name" => name_value]);
            let transport_definition = Definition::new(Some(TRANSPORT_INTERFACE), PhpArray::new());
            transport_definition
                .set_factory(php_array![
                    Reference::new("messenger.transport_factory"),
                    "createTransport"
                ])
                .set_arguments(php_array![
                    get(&transport, "dsn").clone(),
                    options,
                    Reference::new(serializer_id.as_str())
                ])
                .add_tag("messenger.receiver", tags);
            let transport_id = format!("messenger.transport.{name_string}");
            c.set_definition(&transport_id, transport_definition)?;
            sender_aliases.push((name.clone(), transport_id.clone()));
            serializer_ids.insert(transport_id.as_str(), Value::from(serializer_id.as_str()));

            let retry_strategy = array(&transport, "retry_strategy");
            if get(&retry_strategy, "service").is_null() {
                let retry_service_id =
                    format!("messenger.retry.multiplier_retry_strategy.{name_string}");
                let retry_definition =
                    Definition::child("messenger.retry.abstract_multiplier_retry_strategy");
                retry_definition
                    .replace_argument(0, get(&retry_strategy, "max_retries").clone())?
                    .replace_argument(1, get(&retry_strategy, "delay").clone())?
                    .replace_argument(2, get(&retry_strategy, "multiplier").clone())?
                    .replace_argument(3, get(&retry_strategy, "max_delay").clone())?
                    .replace_argument(4, get(&retry_strategy, "jitter").clone())?;
                c.set_definition(&retry_service_id, retry_definition)?;

                transport_retry_references.insert(
                    name.clone(),
                    Value::from(Reference::new(retry_service_id.as_str())),
                );
            } else {
                transport_retry_references.insert(
                    name.clone(),
                    Value::from(Reference::new(string(get(&retry_strategy, "service")))),
                );
            }

            if truthy(&transport, "rate_limiter") {
                if !classes.interface_exists(LIMITER_INTERFACE) {
                    return Err(Error::logic(
                        "Rate limiter cannot be used within Messenger as the RateLimiter component is not installed. Try running \"composer require symfony/rate-limiter\".",
                    ));
                }

                transport_rate_limiter_references.insert(
                    name.clone(),
                    Value::from(Reference::new(format!(
                        "limiter.{}",
                        string(get(&transport, "rate_limiter"))
                    ))),
                );
            }
        }

        if classes.class_exists(DECODE_FAILED_MESSAGE_MIDDLEWARE) {
            c.get_definition("messenger.transport.serializer_locator")?
                .replace_argument(0, Value::Array(serializer_references_by_transport))?;
        } else {
            c.remove_definition("messenger.middleware.decode_failed_message_middleware");
        }

        let mut sender_references = PhpArray::new();
        for (alias, transport_id) in &sender_aliases {
            sender_references.insert(
                alias.clone(),
                Value::from(Reference::new(transport_id.as_str())),
            );
        }
        for (_, transport_id) in &sender_aliases {
            sender_references.insert(
                transport_id.as_str(),
                Value::from(Reference::new(transport_id.as_str())),
            );
        }

        for transport in transports.values() {
            let transport = transport.as_array().cloned().unwrap_or_default();
            if truthy(&transport, "failure_transport") {
                let name = string(get(&transport, "failure_transport"));
                if !sender_references.contains_key(&Key::from(name.as_str())) {
                    return Err(Error::logic(format!(
                        "Invalid Messenger configuration: the failure transport \"{name}\" is not a valid transport or service id."
                    )));
                }
            }
        }

        let failure_transport_references_by_transport_name: PhpArray = failure_transports_by_name
            .iter()
            .map(|(k, name)| {
                (
                    k.clone(),
                    sender_references
                        .get(&Key::from(string(name).as_str()))
                        .cloned()
                        .unwrap_or(Value::Null),
                )
            })
            .collect();

        let mut message_to_senders_mapping = PhpArray::new();
        let wildcard =
            php_pcre::Pcre::new(NAMESPACE_WILDCARD).map_err(|e| Error::logic(e.to_string()))?;
        for (message, message_senders) in array(config, "routing").iter() {
            let message_name = key(message);
            if message_name != "*"
                && !classes.class_exists(&message_name)
                && !classes.interface_exists(&message_name)
                && !wildcard
                    .is_match(message_name.as_bytes())
                    .map_err(|e| Error::logic(e.to_string()))?
            {
                if message_name.contains('*') {
                    return Err(Error::logic(format!(
                        "Invalid Messenger routing configuration: invalid namespace \"{message_name}\" wildcard."
                    )));
                }

                return Err(Error::logic(format!(
                    "Invalid Messenger routing configuration: class or interface \"{message_name}\" not found."
                )));
            }

            // make sure senderAliases contains all senders
            for sender in message_senders
                .as_array()
                .map(PhpArray::values)
                .into_iter()
                .flatten()
            {
                let sender = string(sender);
                if !sender_references.contains_key(&Key::from(sender.as_str())) {
                    return Err(Error::logic(format!(
                        "Invalid Messenger routing configuration: the \"{message_name}\" class is being routed to a sender called \"{sender}\". This is not a valid transport or service id."
                    )));
                }
            }

            message_to_senders_mapping.insert(message.clone(), message_senders.clone());
        }

        let senders_service_locator =
            ServiceLocatorTagPass::register(&mut c, &sender_references, None)?;

        c.get_definition("messenger.senders_locator")?
            .replace_argument(0, Value::Array(message_to_senders_mapping.clone()))?
            .replace_argument(1, senders_service_locator.clone())?;

        let mut message_to_serializers_mapping = PhpArray::new();
        for (message, senders) in message_to_senders_mapping.iter() {
            let mut serializers = PhpArray::new();
            for sender in senders
                .as_array()
                .map(PhpArray::values)
                .into_iter()
                .flatten()
            {
                let sender = string(sender);
                // $senderAliases[$sender] ?? $sender
                let transport_id = sender_aliases
                    .iter()
                    .find(|(alias, _)| *alias == Key::from(sender.as_str()))
                    .map_or_else(|| sender.clone(), |(_, id)| id.clone());
                let serializer_id = serializer_ids
                    .get(&Key::from(transport_id.as_str()))
                    .cloned()
                    .unwrap_or(Value::Null);
                serializers.insert(Key::from(string(&serializer_id).as_str()), serializer_id);
            }
            message_to_serializers_mapping.insert(
                message.clone(),
                Value::Array(PhpArray::list(serializers.keys().map(|k| match k {
                    Key::Int(i) => Value::Int(*i),
                    Key::Str(s) => Value::String(s.clone()),
                }))),
            );
        }

        // Transports can carry any message class regardless of routing, so every transport
        // serializer must be decoration-eligible whenever signing is requested.
        message_to_serializers_mapping.insert(
            "*",
            Value::Array(PhpArray::list(
                unique_values(&serializer_ids).values().cloned(),
            )),
        );

        c.get_definition("messenger.signing_serializer")?
            .replace_argument(2, Value::Array(message_to_serializers_mapping))?;

        c.get_definition("messenger.retry.send_failed_message_for_retry_listener")?
            .replace_argument(0, senders_service_locator)?;

        c.get_definition("messenger.retry_strategy_locator")?
            .replace_argument(0, Value::Array(transport_retry_references))?;

        if transport_rate_limiter_references.is_empty() {
            c.remove_definition("messenger.rate_limiter_locator");
        } else {
            c.get_definition("messenger.rate_limiter_locator")?
                .replace_argument(0, Value::Array(transport_rate_limiter_references))?;
        }

        if failure_transports.is_empty() {
            for id in [
                "messenger.failure.send_failed_message_to_failure_transport_listener",
                "console.command.messenger_failed_messages_retry",
                "console.command.messenger_failed_messages_show",
                "console.command.messenger_failed_messages_remove",
            ] {
                c.remove_definition(id);
            }
        } else {
            if has_console {
                for id in [
                    "console.command.messenger_failed_messages_retry",
                    "console.command.messenger_failed_messages_show",
                    "console.command.messenger_failed_messages_remove",
                ] {
                    c.get_definition(id)?
                        .replace_argument(0, failure_transport.clone())?;
                }
            }

            let failure_transports_by_transport_name_service_locator =
                ServiceLocatorTagPass::register(
                    &mut c,
                    &failure_transport_references_by_transport_name,
                    None,
                )?;
            c.get_definition(
                "messenger.failure.send_failed_message_to_failure_transport_listener",
            )?
            .replace_argument(0, failure_transports_by_transport_name_service_locator)?
            .replace_argument(2, Value::Array(failure_transports_by_name))?;
        }

        if !c.has_definition("console.command.messenger_consume_messages") {
            c.remove_definition("messenger.listener.reset_services");
        }
        Ok(())
    }
}
