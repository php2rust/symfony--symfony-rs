//! The command services of the bundle's `console.php` (feature
//! `console`).
//!
//! `messenger:consume` gets no worker factory: `--concurrency` needs one,
//! which an application gives when it makes the command itself.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::SharedCommand;
use symfony_console::command::command::Command;
use symfony_dependency_injection::bundle_support::config;
use symfony_dependency_injection::bundle_support::service::string_argument;
use symfony_dependency_injection::class_metadata::{ClassRegistry, ParameterMetadata};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::logger_object::logger_of;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;
use symfony_rate_limiter::service_object::RateLimiterFactoryObject;

use super::components::{cooldown_strategy_of, failure_transports, inbox_of};
use super::listeners::{reset_services_listener_of, restart_signal_pool};
use super::transport::{receiver_of, transport_of};
use super::{
    LocatorContainer, MessageBusObject, add, argument, declare_constructor, middleware,
    optional_strings, php_serializer_of, strings, type_error,
};
use crate::command::{
    BusMapping, ConsumeMessagesCommand, ConsumeOptions, DebugCommand, DebugRouting,
    FailedMessagesRemoveCommand, FailedMessagesRetryCommand, FailedMessagesShowCommand,
    RetryOptions, SetupTransportsCommand, ShowMessagesCommand, StatsCommand, StopWorkersCommand,
};
use crate::transport::sender::{AsMessage, AsMessageMap};

macro_rules! command {
    ($name:literal) => {
        concat!("Symfony\\Component\\Messenger\\Command\\", $name)
    };
}

const CONSUME_MESSAGES: &str = command!("ConsumeMessagesCommand");
const FAILED_MESSAGES_RETRY: &str = command!("FailedMessagesRetryCommand");
const STOP_WORKERS: &str = command!("StopWorkersCommand");

/// The command as a service.
fn service(command: symfony_console::Result<Command>) -> Result<Value> {
    command
        .map(|command| SharedCommand::new(command).to_value())
        .map_err(|error| Error::new(ErrorKind::Other(error.class().to_owned()), error.message()))
}

/// The service locator argument at `position` (from 0) as a container of
/// `T`.
fn locator<T: ?Sized + Send + Sync + 'static>(
    arguments: &PhpArray,
    position: i64,
    name: &str,
    convert: fn(&Value) -> Option<Arc<T>>,
) -> Arc<LocatorContainer<T>> {
    Arc::new(LocatorContainer {
        locator: argument(arguments, position, name),
        convert,
    })
}

/// [`locator`], `None` when the argument is `null`.
fn optional_locator<T: ?Sized + Send + Sync + 'static>(
    arguments: &PhpArray,
    position: i64,
    name: &str,
    convert: fn(&Value) -> Option<Arc<T>>,
) -> Option<Arc<LocatorContainer<T>>> {
    let given = argument(arguments, position, name);
    symfony_dependency_injection::object::downcast::<ServiceLocator>(&given)?;
    Some(locator(arguments, position, name, convert))
}

/// `?array $signals`.
fn signals(arguments: &PhpArray, position: i64) -> Option<Vec<i64>> {
    argument(arguments, position, "signals")
        .as_array()
        .map(|signals| {
            signals
                .values()
                .map(php2rs_compatibility_tools::value::ops::to_int)
                .collect()
        })
}

/// `EventDispatcherInterface $eventDispatcher` at `position` (from 0).
fn event_dispatcher(
    arguments: &PhpArray,
    class: &str,
    position: i64,
) -> Result<Arc<dyn symfony_event_dispatcher::EventDispatcherInterface>> {
    let dispatcher = argument(arguments, position, "eventDispatcher");
    full_dispatcher_of(&dispatcher).ok_or_else(|| {
        type_error(
            &format!("{class}::__construct"),
            position + 1,
            "eventDispatcher",
            "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface",
            &dispatcher,
        )
    })
}

/// `new ConsumeMessagesCommand($routableBus, $receiverLocator,
/// $eventDispatcher, $logger, $receiverNames, $resetServicesListener,
/// $busIds, $rateLimiterLocator, $signals, $console,
/// $cooldownStrategyLocator)`.
fn new_consume_messages(arguments: &PhpArray) -> Result<Value> {
    let bus = argument(arguments, 0, "routableBus");
    let routable_bus = MessageBusObject::routable_of(&bus).ok_or_else(|| {
        type_error(
            &format!("{CONSUME_MESSAGES}::__construct"),
            1,
            "routableBus",
            super::ROUTABLE_MESSAGE_BUS,
            &bus,
        )
    })?;
    let options = ConsumeOptions {
        logger: logger_of(&argument(arguments, 3, "logger")),
        receiver_names: optional_strings(arguments, 4, "receiverNames").unwrap_or_default(),
        reset_services_listener: reset_services_listener_of(&argument(
            arguments,
            5,
            "resetServicesListener",
        )),
        bus_ids: optional_strings(arguments, 6, "busIds").unwrap_or_default(),
        rate_limiter_locator: optional_locator(
            arguments,
            7,
            "rateLimiterLocator",
            RateLimiterFactoryObject::of,
        )
        .map(|locator| locator as _),
        signals: signals(arguments, 8),
        worker_factory: None,
        cooldown_strategy_locator: optional_locator(
            arguments,
            10,
            "cooldownStrategyLocator",
            cooldown_strategy_of,
        )
        .map(|locator| locator as _),
    };
    service(ConsumeMessagesCommand::command(
        routable_bus,
        locator(arguments, 1, "receiverLocator", receiver_of),
        event_dispatcher(arguments, CONSUME_MESSAGES, 2)?,
        options,
    ))
}

/// The string pairs of an array.
fn pairs(array: &PhpArray) -> Vec<(String, String)> {
    array
        .iter()
        .map(|(key, value)| (config::key(key), config::string(value)))
        .collect()
}

/// The lists of strings of an array.
fn lists(array: &PhpArray) -> Vec<(String, Vec<String>)> {
    array
        .iter()
        .map(|(key, value)| (config::key(key), value.as_array().map_or_default(strings)))
        .collect()
}

/// The items of an array value.
fn items(value: &Value) -> PhpArray {
    value.as_array().cloned().unwrap_or_default()
}

/// `$mapping`: `[$bus => [$message => [[$handler, $options], ...]]]`.
fn bus_mapping(mapping: &PhpArray) -> BusMapping {
    mapping
        .iter()
        .map(|(bus, messages)| {
            let messages = items(messages)
                .iter()
                .map(|(message, handlers)| {
                    let handlers = items(handlers)
                        .values()
                        .map(items)
                        .map(|handler| {
                            let mut values = handler.values();
                            let id = values.next().map_or_default(config::string);
                            (id, values.next().map_or_default(items))
                        })
                        .collect();
                    (config::key(message), handlers)
                })
                .collect();
            (config::key(bus), messages)
        })
        .collect()
}

/// `new DebugCommand($mapping, $sendersMap, $senderAliases,
/// $attributeMessages, $failureTransports, $handlerTransports,
/// $middleware)`: the `#[AsMessage]` attributes are those of
/// `$attributeMessages`.
fn new_debug(arguments: &PhpArray) -> Result<Value> {
    let array = |position: i64, name: &str| items(&argument(arguments, position, name));
    let attribute_messages = lists(&array(3, "attributeMessages"));
    let attributes = AsMessageMap(
        attribute_messages
            .iter()
            .map(|(class, transport)| {
                let attribute = AsMessage {
                    transport: transport.clone(),
                    ..AsMessage::default()
                };
                (class.clone(), vec![attribute])
            })
            .collect(),
    );
    let middleware = array(6, "middleware")
        .iter()
        .map(|(bus, middleware)| {
            let middleware = items(middleware)
                .values()
                .map(items)
                .map(|item| {
                    let mut values = item.values();
                    let id = values.next().map_or_default(config::string);
                    let class = values.next().filter(|class| !class.is_null());
                    (id, class.map(config::string))
                })
                .collect();
            (config::key(bus), middleware)
        })
        .collect();
    let routing = DebugRouting {
        senders_map: lists(&array(1, "sendersMap")),
        sender_aliases: pairs(&array(2, "senderAliases")),
        attribute_messages,
        failure_transports: pairs(&array(4, "failureTransports")),
        handler_transports: lists(&array(5, "handlerTransports")),
        middleware,
    };
    service(DebugCommand::command(
        bus_mapping(&array(0, "mapping")),
        routing,
        attributes,
    ))
}

/// `new FailedMessagesRetryCommand($globalReceiverName,
/// $failureTransports, $messageBus, $eventDispatcher, $logger,
/// $phpSerializer, $signals, $clock)`.
fn new_failed_messages_retry(arguments: &PhpArray) -> Result<Value> {
    service(FailedMessagesRetryCommand::command(
        string_argument(arguments, 0, "globalReceiverName"),
        failure_transports(argument(arguments, 1, "failureTransports")),
        middleware::bus_argument(arguments, FAILED_MESSAGES_RETRY, 2, "messageBus")?,
        event_dispatcher(arguments, FAILED_MESSAGES_RETRY, 3)?,
        RetryOptions {
            logger: logger_of(&argument(arguments, 4, "logger")),
            php_serializer: php_serializer_of(&argument(arguments, 5, "phpSerializer")),
            signals: signals(arguments, 6),
            clock: clock(arguments, 7),
        },
    ))
}

/// `?ClockInterface $clock`.
fn clock(arguments: &PhpArray, position: i64) -> Option<Arc<dyn symfony_clock::PsrClockInterface>> {
    symfony_clock::object::clock_of(&argument(arguments, position, "clock"))
        .map(|clock| clock as Arc<dyn symfony_clock::PsrClockInterface>)
}

/// Declares the constructors of the commands to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add(registry, CONSUME_MESSAGES, new_consume_messages);
    add(registry, command!("DebugCommand"), new_debug);
    // MessengerPass sets the argument `$middleware` by its name
    declare_constructor(
        registry,
        command!("DebugCommand"),
        [
            "mapping",
            "sendersMap",
            "senderAliases",
            "attributeMessages",
            "failureTransports",
            "handlerTransports",
            "middleware",
        ]
        .map(|name| {
            ParameterMetadata::new(name, Some("array")).with_default(PhpArray::new().into())
        })
        .to_vec(),
    );
    add(registry, command!("SetupTransportsCommand"), |a| {
        service(SetupTransportsCommand::command(
            locator(a, 0, "transportLocator", transport_of),
            optional_strings(a, 1, "transportNames").unwrap_or_default(),
            optional_locator(a, 2, "inboxLocator", inbox_of).map(|locator| locator as _),
        ))
    });
    add(registry, STOP_WORKERS, |a| {
        service(StopWorkersCommand::command(restart_signal_pool(
            a,
            STOP_WORKERS,
            0,
            "restartSignalCachePool",
        )?))
    });
    add(registry, FAILED_MESSAGES_RETRY, new_failed_messages_retry);
    add(registry, command!("FailedMessagesShowCommand"), |a| {
        service(FailedMessagesShowCommand::command(
            string_argument(a, 0, "globalFailureReceiverName"),
            failure_transports(argument(a, 1, "failureTransports")),
            php_serializer_of(&argument(a, 2, "phpSerializer")),
            clock(a, 3),
        ))
    });
    add(registry, command!("FailedMessagesRemoveCommand"), |a| {
        service(FailedMessagesRemoveCommand::command(
            string_argument(a, 0, "globalFailureReceiverName"),
            failure_transports(argument(a, 1, "failureTransports")),
            php_serializer_of(&argument(a, 2, "phpSerializer")),
            clock(a, 3),
        ))
    });
    add(registry, command!("StatsCommand"), |a| {
        let names = optional_strings(a, 1, "transportNames").unwrap_or_default();
        service(StatsCommand::command(
            locator(a, 0, "transportLocator", transport_of),
            names.into_iter().map(Into::into).collect(),
        ))
    });
    add(registry, command!("ShowMessagesCommand"), |a| {
        service(ShowMessagesCommand::command(
            locator(a, 0, "receiverLocator", receiver_of),
            optional_strings(a, 1, "receiverNames").unwrap_or_default(),
            php_serializer_of(&argument(a, 2, "phpSerializer")),
        ))
    });
}
