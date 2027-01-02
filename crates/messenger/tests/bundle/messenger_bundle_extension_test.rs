//! Port of MessengerBundleExtensionTest.php and its fixtures. The class
//! registry has the optional classes: upstream runs this test inside the
//! monorepo, where every component and bridge is there.
//!
//! Upstream: symfony/messenger Tests/DependencyInjection/MessengerBundleExtensionTest.php Tests/DependencyInjection/Fixtures/messenger.php Tests/DependencyInjection/Fixtures/messenger_bus_name_stamp.php Tests/DependencyInjection/Fixtures/messenger_claim_check.php Tests/DependencyInjection/Fixtures/messenger_deduplication_lock_factory.php Tests/DependencyInjection/Fixtures/messenger_disabled.php Tests/DependencyInjection/Fixtures/messenger_identity_stamps.php Tests/DependencyInjection/Fixtures/messenger_inbox.php Tests/DependencyInjection/Fixtures/messenger_middleware_factory_erroneous_format.php Tests/DependencyInjection/Fixtures/messenger_multiple_buses.php Tests/DependencyInjection/Fixtures/messenger_multiple_failure_transports.php Tests/DependencyInjection/Fixtures/messenger_multiple_failure_transports_global.php Tests/DependencyInjection/Fixtures/messenger_outbox.php Tests/DependencyInjection/Fixtures/messenger_reject_redelivered_messages_disabled.php Tests/DependencyInjection/Fixtures/messenger_reject_redelivered_messages_disabled_explicit_bus.php Tests/DependencyInjection/Fixtures/messenger_routing.php Tests/DependencyInjection/Fixtures/messenger_routing_invalid_transport.php Tests/DependencyInjection/Fixtures/messenger_routing_invalid_wildcard.php Tests/DependencyInjection/Fixtures/messenger_routing_legacy_senders.php Tests/DependencyInjection/Fixtures/messenger_routing_single.php Tests/DependencyInjection/Fixtures/messenger_sign.php Tests/DependencyInjection/Fixtures/messenger_transport.php Tests/DependencyInjection/Fixtures/messenger_transport_serializer.php Tests/DependencyInjection/Fixtures/messenger_transports.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use std::collections::BTreeSet;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::bundle::MessengerBundle;
use php2rs_rustfony_messenger::dependency_injection::MessengerPass;
use php2rs_rustfony_messenger::dependency_injection::services::{middleware_of, register_classes};
use php2rs_rustfony_messenger::middleware::StackMiddleware;
use rstest::rstest;
use symfony_bundle_test::{configured, container, plain, reference_id, registry};
use symfony_dependency_injection::argument::{Argument, IteratorArgument};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, Reflector,
};
use symfony_dependency_injection::compiler::{
    Pass, PassType, ResolveChildDefinitionsPass, ResolveTaggedIteratorArgumentPass,
};
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_dependency_injection::loader::{ConfigArguments, lock};
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Parameter, Reference, Result,
};
use symfony_deprecation_contracts::collect;
use symfony_uid::uuid::{Uuid, UuidClass};

use crate::harness::message_id;
use crate::support::{DUMMY_MESSAGE, SECOND_MESSAGE, dummy_message};

const AS_MESSAGE: &str = "Symfony\\Component\\Messenger\\Attribute\\AsMessage";
const AS_MESSAGE_HANDLER: &str = "Symfony\\Component\\Messenger\\Attribute\\AsMessageHandler";
const MESSAGE_BUS_INTERFACE: &str = "Symfony\\Component\\Messenger\\MessageBusInterface";
const FAILED_MESSAGE_REPOSITORY: &str =
    "Symfony\\Component\\Messenger\\Failure\\FailedMessageRepository";
const SIGNING_SERIALIZER: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\SigningSerializer";
const STAMP_HEADER_MAPPER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\StampHeaderMapperInterface";
const INBOX_SCHEMA_LISTENER: &str =
    "Symfony\\Bridge\\Doctrine\\SchemaListener\\MessengerInboxDoctrineSchemaListener";
const DOCTRINE_INBOX: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Inbox\\DoctrineInbox";
const LOGIC_EXCEPTION: &str = "Symfony\\Component\\DependencyInjection\\Exception\\LogicException";
const SENDERS_DEPRECATION: &str = "Since symfony/framework-bundle 8.1: Using the \"senders\" nesting level for messenger routing configuration is deprecated and will be removed in version 9.0. Use a flat list of senders instead.";

const DEDUPLICATION_SERVICES: [&str; 2] = [
    "messenger.middleware.deduplicate_middleware",
    "messenger.failure.release_deduplication_lock_on_failure_listener",
];

/// The classes of the bridges that the extension looks for.
pub(super) fn register_bridges(registry: &mut ClassRegistry) {
    let bridge = "Symfony\\Component\\Messenger\\Bridge";
    for class in [
        &format!("{bridge}\\Amqp\\Transport\\AmqpTransportFactory"),
        &format!("{bridge}\\AmpSql\\Transport\\AmpSqlTransportFactory"),
        &format!("{bridge}\\Redis\\Transport\\RedisTransportFactory"),
        &format!("{bridge}\\AmazonSqs\\Transport\\AmazonSqsTransportFactory"),
        &format!("{bridge}\\Beanstalkd\\Transport\\BeanstalkdTransportFactory"),
        &format!("{bridge}\\MongoDb\\Transport\\MongoDbTransportFactory"),
        DOCTRINE_INBOX,
        INBOX_SCHEMA_LISTENER,
    ] {
        registry.add_class(ClassMetadata::class(class));
    }
}

/// The optional classes and interfaces of the other components that the
/// extension looks for.
pub(super) fn register_optional_classes(registry: &mut ClassRegistry) {
    for class in [
        "Symfony\\Component\\Console\\Application",
        "Symfony\\Component\\Lock\\LockFactory",
        "Symfony\\Component\\Stopwatch\\Stopwatch",
        DUMMY_MESSAGE,
        SECOND_MESSAGE,
    ] {
        if registry.class(class).is_none() {
            registry.add_class(ClassMetadata::class(class));
        }
    }
    for interface in [
        "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface",
        "Symfony\\Component\\Validator\\Validator\\ValidatorInterface",
        "Symfony\\Component\\RateLimiter\\LimiterInterface",
    ] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
}

/// `createContainer()`.
fn create_container() -> ContainerBuilder {
    let registry = registry(|registry| {
        symfony_uid::bundle::services::register_classes(registry);
        register_classes(registry);
        register_bridges(registry);
        register_optional_classes(registry);
    });
    let parameters = php_array![
        "kernel.debug" => false,
        "kernel.project_dir" => "/project",
        "kernel.secret" => "s3cr3t",
    ];
    let mut container = container(&registry, &parameters).unwrap();
    // stands in for CacheBundle, which owns the parent of the worker-restart pool
    container.register("cache.app", Some("stdClass")).unwrap();
    let config = container.get_compiler_pass_config();
    config.set_before_optimization_passes(Vec::new());
    config.set_optimization_passes(vec![Pass::new(ResolveChildDefinitionsPass::default())]);
    config.set_before_removing_passes(Vec::new());
    config.set_removing_passes(Vec::new());
    config.set_after_removing_passes(Vec::new());
    container
}

/// `createContainerFromClosure($closure)`, or what it throws.
fn try_create_from_closure(
    closure: impl Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync + 'static,
) -> Result<ContainerBuilder> {
    let mut container = configured(
        &[&MessengerBundle::bundle()],
        create_container(),
        move |file: &ConfigArguments| closure(&mut lock(&file.container)),
    )?;
    container.compile(false)?;
    Ok(container)
}

/// `createContainerFromClosure()` with a closure that only calls
/// `$container->loadFromExtension('messenger', $config)`.
fn try_create(config: PhpArray) -> Result<ContainerBuilder> {
    try_create_from_closure(move |container| load(container, config.clone()))
}

#[track_caller]
fn create(config: PhpArray) -> ContainerBuilder {
    try_create(config).unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
}

fn load(container: &mut ContainerBuilder, config: PhpArray) -> Result<()> {
    container.load_from_extension("messenger", Some(config))?;
    Ok(())
}

/// `createContainerFromFile($file, false)`, the passes added, and
/// `compile()`.
#[track_caller]
fn create_with(config: PhpArray, passes: impl IntoIterator<Item = Pass>) -> ContainerBuilder {
    let mut container = configured(
        &[&MessengerBundle::bundle()],
        create_container(),
        move |file: &ConfigArguments| load(&mut lock(&file.container), config.clone()),
    )
    .unwrap();
    for pass in passes {
        container
            .add_compiler_pass(pass, PassType::BeforeOptimization, 0)
            .unwrap();
    }
    container
        .compile(false)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));
    container
}

fn messenger_pass() -> [Pass; 1] {
    [Pass::new(MessengerPass::new())]
}

/// `$this->expectException(...)` and `$this->expectExceptionMessage(...)`.
#[track_caller]
fn assert_error(class: &str, message: &str, config: PhpArray) {
    let e = try_create(config).map(drop).expect_err("an exception");
    assert_eq!((class, message), (&*e.class(), &*e.message()));
}

/// `$container->getDefinition($id)`.
#[track_caller]
fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container
        .get_definition(id)
        .unwrap_or_else(|e| panic!("{}", e.message()))
}

/// `$container->getDefinition($id)->getArguments()`, a reference written
/// as `@id`.
#[track_caller]
fn arguments(container: &ContainerBuilder, id: &str) -> PhpArray {
    plain(&definition(container, id).arguments())
}

/// `$container->getDefinition($id)->getArgument($index)`, a reference
/// written as `@id`.
#[track_caller]
fn argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    let argument = raw_argument(container, id, index);
    let mut argument = plain(&php_array![argument]);
    argument.remove(&Key::Int(0)).unwrap()
}

#[track_caller]
fn raw_argument(container: &ContainerBuilder, id: &str, index: i64) -> Value {
    let definition = definition(container, id);
    definition.argument(index).unwrap()
}

/// The id and the invalid behavior of a reference.
#[track_caller]
fn behavior(container: &ContainerBuilder, id: &str, index: i64) -> (String, InvalidBehavior) {
    let argument = raw_argument(container, id, index);
    let reference = Reference::from_value(&argument).expect("a reference");
    (reference.id().to_owned(), reference.invalid_behavior())
}

fn ignored(id: &str) -> (String, InvalidBehavior) {
    (id.to_owned(), InvalidBehavior::Ignore)
}

/// The services of the locator that the argument refers to, by name.
#[track_caller]
fn located(container: &ContainerBuilder, id: &str, index: i64) -> PhpArray {
    let locator = reference_id(&raw_argument(container, id, index));
    let services = raw_argument(container, &locator, 0);
    services
        .as_array()
        .unwrap()
        .iter()
        .map(|(name, value)| {
            let value = Argument::from_value(value)
                .and_then(|argument| argument.values().values().next().cloned())
                .unwrap_or_else(|| value.clone());
            (
                name.clone(),
                Value::from(format!("@{}", reference_id(&value))),
            )
        })
        .collect()
}

fn keys(array: &PhpArray) -> Vec<String> {
    let text = |key: &Key| String::from_utf8_lossy(&key.bytes()).into_owned();
    array.keys().map(text).collect()
}

/// `$container->getDefinition($id)->getTag($tag)`.
#[track_caller]
fn tag(container: &ContainerBuilder, id: &str, tag: &str) -> PhpArray {
    definition(container, id).tag(tag)
}

/// `[$attributes]`, the attributes of one `messenger.receiver` tag.
fn receiver_tag(alias: &str, is_failure_transport: bool, priority: i64) -> PhpArray {
    php_array![php_array![
        "alias" => alias,
        "is_failure_transport" => is_failure_transport,
        "priority" => priority,
    ]]
}

/// `$container->getParameter($bus.'.middleware')`.
#[track_caller]
fn middleware(container: &ContainerBuilder, bus: &str) -> Vec<Value> {
    let middleware = container
        .get_parameter(&format!("{bus}.middleware"))
        .unwrap();
    middleware.as_array().unwrap().values().cloned().collect()
}

/// `array_column($middleware, 'id')`.
pub(super) fn middleware_ids(container: &ContainerBuilder, bus: &str) -> Vec<String> {
    let id = |middleware: &Value| {
        let id = middleware.as_array().unwrap().get(&"id".into()).unwrap();
        id.to_php_string().unwrap().to_string_lossy().into_owned()
    };
    middleware(container, bus).iter().map(id).collect()
}

/// `['id' => $id]`.
fn only_id(id: &str) -> Value {
    Value::Array(php_array!["id" => id])
}

/// `getBusMiddlewareIds($container, $busId)`.
fn bus_middleware_ids(container: &ContainerBuilder, bus: &str) -> Vec<String> {
    let argument = raw_argument(container, bus, 0);
    let argument = IteratorArgument::from_value(&argument).unwrap();
    argument.values().values().map(reference_id).collect()
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|&id| id.to_owned()).collect()
}

/// Fixtures/messenger.php
pub(super) fn messenger() -> PhpArray {
    php_array![
        "routing" => php_array![
            DUMMY_MESSAGE => php_array!["sender.bar", "sender.biz"],
            SECOND_MESSAGE => "sender.foo",
        ],
        "transports" => php_array![
            "sender.biz" => "null://",
            "sender.bar" => "null://",
            "sender.foo" => "null://",
        ],
    ]
}

/// Fixtures/messenger_reject_redelivered_messages_disabled_explicit_bus.php
fn messenger_reject_redelivered_messages_disabled_explicit_bus() -> PhpArray {
    php_array![
        "reject_redelivered_messages" => false,
        "default_bus" => "messenger.bus.default",
        "buses" => php_array![
            "messenger.bus.default" => Value::Null,
            "messenger.bus.commands" => php_array![
                "middleware" => php_array!["reject_redelivered_message_middleware"],
            ],
        ],
    ]
}

/// Fixtures/messenger_identity_stamps.php
fn messenger_identity_stamps() -> PhpArray {
    php_array!["identity_stamps" => true]
}

/// Fixtures/messenger_multiple_failure_transports.php
fn messenger_multiple_failure_transports() -> PhpArray {
    php_array![
        "transports" => php_array![
            "transport_1" => php_array![
                "dsn" => "null://",
                "failure_transport" => "failure_transport_1",
            ],
            "transport_2" => "null://",
            "transport_3" => php_array![
                "dsn" => "null://",
                "failure_transport" => "failure_transport_3",
            ],
            "failure_transport_1" => "null://",
            "failure_transport_3" => "null://",
        ],
    ]
}

/// Fixtures/messenger_multiple_failure_transports_global.php
fn messenger_multiple_failure_transports_global() -> PhpArray {
    php_array![
        "failure_transport" => "failure_transport_global",
        "transports" => php_array![
            "transport_1" => php_array![
                "dsn" => "null://",
                "failure_transport" => "failure_transport_1",
            ],
            "transport_2" => "null://",
            "transport_3" => php_array![
                "dsn" => "null://",
                "failure_transport" => "failure_transport_3",
            ],
            "failure_transport_global" => "null://",
            "failure_transport_1" => "null://",
            "failure_transport_3" => "null://",
        ],
    ]
}

/// Fixtures/messenger_transports.php
fn messenger_transports() -> PhpArray {
    php_array![
        "failure_transport" => "failed",
        "serializer" => php_array![
            "default_serializer" => "messenger.transport.symfony_serializer",
        ],
        "transports" => php_array![
            "default" => "amqp://localhost/%2f/messages",
            "customised" => php_array![
                "dsn" => "amqp://localhost/%2f/messages?exchange_name=exchange_name",
                "options" => php_array!["queue" => php_array!["name" => "Queue"]],
                "serializer" => "messenger.transport.native_php_serializer",
                "retry_strategy" => php_array![
                    "max_retries" => 10,
                    "delay" => 7,
                    "multiplier" => 3,
                    "max_delay" => 100,
                ],
                "cooldown_strategy" => php_array![
                    "failure_threshold" => 3,
                    "delay" => 500,
                    "multiplier" => 3,
                    "max_delay" => 30000,
                ],
                "rate_limiter" => "customised_worker",
            ],
            "prioritized" => php_array![
                "dsn" => "amqp://localhost/%2f/messages?exchange_name=priority",
                "priority" => 10,
            ],
            "failed" => "in-memory:///",
            "redis" => "redis://127.0.0.1:6379/messages",
            "beanstalkd" => "beanstalkd://127.0.0.1:11300",
            "schedule" => "schedule://default",
        ],
    ]
}

/// Fixtures/messenger_claim_check.php
fn messenger_claim_check() -> PhpArray {
    php_array![
        "transports" => php_array![
            "async" => php_array![
                "dsn" => "in-memory:///",
                "claim_check" => php_array![
                    "cache_pool" => "app.claim_check_pool",
                    "max_size" => 200_000,
                ],
            ],
        ],
    ]
}

/// Fixtures/messenger_sign.php
fn messenger_sign() -> PhpArray {
    php_array![
        "transports" => php_array![
            "async" => php_array![
                "dsn" => "in-memory:///",
                "sign" => true,
                "failure_transport" => "failed",
                "claim_check" => php_array![
                    "cache_pool" => "app.claim_check_pool",
                    "max_size" => 200_000,
                ],
            ],
            "failed" => php_array![
                "dsn" => "in-memory:///",
                "serializer" => "messenger.transport.symfony_serializer",
                "sign" => true,
            ],
            "plain" => "in-memory:///",
        ],
    ]
}

/// Fixtures/messenger_outbox.php
fn messenger_outbox() -> PhpArray {
    php_array![
        "failure_transport" => "failed",
        "transports" => php_array![
            "orders" => php_array![
                "dsn" => "amqp://localhost/%2f/orders",
                "outbox" => "outbox",
            ],
            "outbox" => "doctrine://default?queue_name=outbox",
            "failed" => "doctrine://default?queue_name=failed",
        ],
    ]
}

/// Fixtures/messenger_inbox.php
fn messenger_inbox() -> PhpArray {
    php_array![
        "identity_stamps" => true,
        "failure_transport" => "failed",
        "transports" => php_array![
            "orders" => php_array![
                "dsn" => "amqp://localhost/%2f/orders",
                "outbox" => "outbox",
                "inbox" => true,
            ],
            "invoices" => php_array![
                "dsn" => "amqp://localhost/%2f/invoices",
                "failure_transport" => "failed_invoices",
                "inbox" => php_array![
                    "connection" => "billing",
                    "table_name" => "billing_inbox",
                    "retention" => 86400,
                ],
            ],
            "outbox" => "doctrine://default?queue_name=outbox",
            "failed" => "doctrine://default?queue_name=failed",
            "failed_invoices" => "doctrine://default?queue_name=failed_invoices",
        ],
    ]
}

/// Fixtures/messenger_routing.php
fn messenger_routing() -> PhpArray {
    php_array![
        "serializer" => php_array![
            "default_serializer" => "messenger.transport.symfony_serializer",
        ],
        "routing" => php_array![
            DUMMY_MESSAGE => php_array!["amqp", "messenger.transport.audit"],
            SECOND_MESSAGE => php_array!["amqp", "audit"],
            "Symfony\\*" => "amqp",
            "*" => "amqp",
        ],
        "transports" => php_array![
            "amqp" => "amqp://localhost/%2f/messages",
            "audit" => "null://",
        ],
    ]
}

/// Fixtures/messenger_routing_legacy_senders.php
fn messenger_routing_legacy_senders() -> PhpArray {
    php_array![
        "serializer" => php_array![
            "default_serializer" => "messenger.transport.symfony_serializer",
        ],
        "routing" => php_array![
            DUMMY_MESSAGE => php_array!["amqp", "messenger.transport.audit"],
            SECOND_MESSAGE => php_array!["senders" => php_array!["amqp", "audit"]],
            "Symfony\\*" => "amqp",
            "*" => "amqp",
        ],
        "transports" => php_array![
            "amqp" => "amqp://localhost/%2f/messages",
            "audit" => "null://",
        ],
    ]
}

/// Fixtures/messenger_routing_single.php
fn messenger_routing_single() -> PhpArray {
    php_array![
        "routing" => php_array![DUMMY_MESSAGE => php_array!["amqp"]],
        "transports" => php_array!["amqp" => "amqp://localhost/%2f/messages"],
    ]
}

/// Fixtures/messenger_routing_invalid_wildcard.php
fn messenger_routing_invalid_wildcard() -> PhpArray {
    php_array![
        "serializer" => php_array![
            "default_serializer" => "messenger.transport.symfony_serializer",
        ],
        "routing" => php_array!["Symfony\\*\\DummyMessage" => php_array!["audit"]],
        "transports" => php_array!["audit" => "null://"],
    ]
}

/// Fixtures/messenger_routing_invalid_transport.php
fn messenger_routing_invalid_transport() -> PhpArray {
    php_array![
        "serializer" => php_array![
            "default_serializer" => "messenger.transport.symfony_serializer",
        ],
        "routing" => php_array![DUMMY_MESSAGE => "invalid"],
        "transports" => php_array!["amqp" => "amqp://localhost/%2f/messages"],
    ]
}

/// Fixtures/messenger_transport.php
fn messenger_transport() -> PhpArray {
    php_array![
        "serializer" => php_array![
            "default_serializer" => "messenger.transport.symfony_serializer",
            "symfony_serializer" => php_array![
                "format" => "csv",
                "context" => php_array!["enable_max_depth" => true],
            ],
        ],
        "transports" => php_array!["default" => "amqp://localhost/%2f/messages"],
    ]
}

/// Fixtures/messenger_transport_serializer.php
fn messenger_transport_serializer() -> PhpArray {
    php_array![
        "serializer" => php_array![
            "default_serializer" => "messenger.transport.symfony_serializer",
            "symfony_serializer" => php_array!["service" => "serializer.api"],
        ],
        "transports" => php_array!["default" => "amqp://localhost/%2f/messages"],
    ]
}

/// Fixtures/messenger_bus_name_stamp.php
fn messenger_bus_name_stamp() -> PhpArray {
    php_array![
        "default_bus" => "messenger.bus.commands",
        "buses" => php_array![
            "messenger.bus.commands" => php_array![
                "default_middleware" => false,
                "middleware" => php_array![
                    "add_bus_name_stamp_middleware",
                    "send_message",
                    "handle_message",
                ],
            ],
            "messenger.bus.events" => php_array!["default_middleware" => true],
        ],
    ]
}

/// Fixtures/messenger_multiple_buses.php
fn messenger_multiple_buses() -> PhpArray {
    php_array![
        "default_bus" => "messenger.bus.commands",
        "buses" => php_array![
            "messenger.bus.commands" => Value::Null,
            "messenger.bus.events" => php_array![
                "middleware" => php_array![
                    php_array![
                        "with_factory" => php_array!["foo", true, php_array!["bar" => "baz"]],
                    ],
                ],
            ],
            "messenger.bus.queries" => php_array![
                "default_middleware" => false,
                "middleware" => php_array!["send_message", "handle_message"],
            ],
        ],
    ]
}

/// Fixtures/messenger_middleware_factory_erroneous_format.php
fn messenger_middleware_factory_erroneous_format() -> PhpArray {
    php_array![
        "buses" => php_array![
            "command_bus" => php_array![
                "middleware" => php_array![
                    php_array!["foo" => php_array!["qux"], "bar" => php_array!["baz"]],
                ],
            ],
        ],
    ]
}

#[test]
fn testMessengerServicesRemovedWhenDisabled() {
    // Fixtures/messenger_disabled.php
    let container = create(php_array!["enabled" => false]);

    let ids = container.get_definitions().keys();
    let messenger: Vec<_> = ids.filter(|id| id.starts_with("messenger.")).collect();
    assert_eq!(Vec::<&str>::new(), messenger);
    for id in [
        "console.command.messenger_consume_messages",
        "console.command.messenger_show",
        "console.command.messenger_debug",
        "console.command.messenger_stop_workers",
        "console.command.messenger_setup_transports",
        "console.command.messenger_failed_messages_retry",
        "console.command.messenger_failed_messages_show",
        "console.command.messenger_failed_messages_remove",
        "serializer.normalizer.flatten_exception",
        "serializer.normalizer.message_stamp",
    ] {
        assert!(!container.has_definition(id), "{id}");
    }
}

#[test]
fn testMessenger() {
    let pass = Pass::new(ResolveTaggedIteratorArgumentPass::default());
    let container = create_with(messenger(), [pass]);

    assert!(container.has_definition("messenger.receiver_locator"));
    assert!(container.has_definition("console.command.messenger_consume_messages"));
    assert!(
        container
            .get_alias("messenger.default_bus")
            .unwrap()
            .is_public()
    );
    assert!(
        !container
            .get_alias(MESSAGE_BUS_INTERFACE)
            .unwrap()
            .is_public()
    );
    let factory = definition(&container, "messenger.transport_factory");
    assert_eq!(
        Some("Symfony\\Component\\Messenger\\Transport\\TransportFactory"),
        factory.class().as_deref()
    );
    let factories = IteratorArgument::from_value(&factory.argument(0).unwrap()).unwrap();
    assert!(factories.is_tagged());
    assert_eq!(
        owned(&[
            "messenger.transport.amqp.factory",
            "messenger.transport.amp_sql.factory",
            "messenger.transport.redis.factory",
            "messenger.transport.sync.factory",
            "messenger.transport.in_memory.factory",
            "messenger.transport.sqs.factory",
            "messenger.transport.beanstalkd.factory",
            "messenger.transport.mongodb.factory",
        ]),
        factories
            .values()
            .values()
            .map(reference_id)
            .collect::<Vec<_>>()
    );
    assert!(container.has_definition("messenger.listener.reset_services"));
    let command = "console.command.messenger_consume_messages";
    assert_eq!(
        Value::from("@messenger.listener.reset_services"),
        argument(&container, command, 5)
    );
    assert_eq!(
        Value::from("%kernel.project_dir%/bin/console"),
        argument(&container, command, 9)
    );

    let sync_factory = "messenger.transport.sync.factory";
    assert_eq!(
        Value::from("@messenger.retry_strategy_locator"),
        argument(&container, sync_factory, 1)
    );
    assert_eq!(PhpArray::new(), located(&container, sync_factory, 2));

    assert_eq!(
        Value::from("@clock"),
        argument(&container, "messenger.transport.mongodb.factory", 0)
    );
}

/// `$configurators[0]($definition, $attribute, $reflector)` for the only
/// configurator of the attribute class.
fn autoconfigure(class: &str, arguments: PhpArray) -> Definition {
    let container = create_with(messenger(), []);
    let configurators = container
        .get_attribute_autoconfigurators()
        .get(class)
        .unwrap();
    assert_eq!(1, configurators.len());
    let definition = Definition::child("");
    let attribute = AttributeMetadata {
        class: class.to_owned(),
        arguments,
    };
    let reflector = Reflector::Class(Arc::new(ClassMetadata::class(DUMMY_MESSAGE)));
    configurators[0](&definition, &attribute, &reflector).unwrap();
    definition
}

#[test]
fn testMessengerAsMessageAttributeIsForwardedToTheTag() {
    let definition = autoconfigure(
        AS_MESSAGE,
        php_array!["serializedTypeName" => "my.type", "serializedTypeNameAliases" => php_array!["my.legacy.type"]],
    );

    assert_eq!(
        php_array![php_array![
            "transport" => Value::Null,
            "serializedTypeName" => "my.type",
            "serializedTypeNameAliases" => php_array!["my.legacy.type"],
        ],],
        definition.tag("messenger.message")
    );
}

#[test]
fn testMessengerAsMessageHandlerTransportIsForwardedToTheTag() {
    let definition = autoconfigure(AS_MESSAGE_HANDLER, php_array!["transport" => "async"]);

    assert_eq!(
        php_array![php_array![
            "bus" => Value::Null,
            "handles" => Value::Null,
            "method" => Value::Null,
            "priority" => Value::Null,
            "sign" => false,
            "transport" => "async",
            "before" => Value::Null,
            "after" => Value::Null,
            "from_transport" => Value::Null,
        ],],
        definition.tag("messenger.message_handler")
    );
}

#[test]
fn testMessengerAsMessageHandlerBeforeAndAfterAreForwardedToTheTag() {
    let definition = autoconfigure(
        AS_MESSAGE_HANDLER,
        php_array!["before" => "a", "after" => php_array!["b", "c::handle"]],
    );

    let tags = definition.tag("messenger.message_handler");
    let tag = tags.get(&Key::Int(0)).and_then(Value::as_array).unwrap();
    assert_eq!(Some(&Value::from("a")), tag.get(&"before".into()));
    let after = Value::Array(php_array!["b", "c::handle"]);
    assert_eq!(Some(&after), tag.get(&"after".into()));
}

#[test]
fn testMessengerChainMiddleware() {
    let container = create_with(messenger(), messenger_pass());

    let chain = "messenger.middleware.chain";
    let arguments = arguments(&container, chain);
    assert_eq!(
        php_array![
            "@messenger.routable_message_bus",
            "@messenger.senders_locator"
        ],
        arguments
            .iter()
            .take(2)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect::<PhpArray>()
    );
    assert!(bus_middleware_ids(&container, "messenger.bus.default").contains(&chain.to_owned()));
    let normalizer = definition(&container, "serializer.normalizer.message_stamp");
    assert!(normalizer.has_tag("serializer.normalizer"));
}

#[test]
fn testMessengerDispatchOnFailure() {
    let container = create_with(messenger(), messenger_pass());

    let middleware = "messenger.middleware.dispatch_on_failure";
    let listener = "messenger.failure.dispatch_on_failure_listener";
    for id in [middleware, listener] {
        assert_eq!(
            Value::from("@messenger.routable_message_bus"),
            argument(&container, id, 0)
        );
        assert_eq!(ignored("logger"), behavior(&container, id, 1));
    }
    let ids = bus_middleware_ids(&container, "messenger.bus.default");
    assert!(ids.contains(&middleware.to_owned()));
    assert!(definition(&container, listener).has_tag("kernel.event_subscriber"));
}

#[test]
fn testMessengerRejectRedeliveredMessagesEnabledByDefault() {
    let container = create_with(messenger(), []);

    assert!(
        middleware(&container, "messenger.bus.default")
            .contains(&only_id("reject_redelivered_message_middleware"))
    );
}

#[test]
fn testMessengerRejectRedeliveredMessagesCanBeDisabled() {
    // Fixtures/messenger_reject_redelivered_messages_disabled.php
    let container = create_with(php_array!["reject_redelivered_messages" => false], []);

    assert!(
        !middleware(&container, "messenger.bus.default")
            .contains(&only_id("reject_redelivered_message_middleware"))
    );
    assert!(container.has_definition("messenger.middleware.reject_redelivered_message_middleware"));
}

#[test]
fn testMessengerRejectRedeliveredMessagesCanStillBeListedOnABusWhenDisabled() {
    let container = create_with(
        messenger_reject_redelivered_messages_disabled_explicit_bus(),
        messenger_pass(),
    );

    let id = "messenger.middleware.reject_redelivered_message_middleware".to_owned();
    assert!(!bus_middleware_ids(&container, "messenger.bus.default").contains(&id));
    assert!(bus_middleware_ids(&container, "messenger.bus.commands").contains(&id));
}

const FLOW_CONTEXT: &str = "messenger.middleware.flow_context";

#[test]
fn testMessengerIdentityStampsAreDisabledByDefault() {
    let container = create_with(messenger(), []);

    assert_eq!(Value::Bool(false), argument(&container, FLOW_CONTEXT, 0));
    assert!(!container.has_definition("messenger.message_id_generator"));
}

#[test]
fn testMessengerIdentityStampsAreEnabledOnTheFlowContextMiddleware() {
    let container = create_with(messenger_identity_stamps(), []);

    assert_eq!(Value::Bool(true), argument(&container, FLOW_CONTEXT, 0));
}

#[test]
fn testMessengerFlowContextMiddlewareRunsBetweenDecodingFailedMessagesAndDispatchAfterCurrentBus() {
    let container = create_with(messenger(), []);

    let middleware = middleware(&container, "messenger.bus.default");
    let position = |id: &str| middleware.iter().position(|m| *m == only_id(id)).unwrap();
    let flow_context = position("flow_context");
    assert_eq!(
        only_id("decode_failed_message_middleware"),
        middleware[flow_context - 1]
    );
    assert!(position("dispatch_after_current_bus") > flow_context);
    assert_eq!(
        Some("Symfony\\Component\\Messenger\\Middleware\\FlowContextMiddleware"),
        definition(&container, FLOW_CONTEXT).class().as_deref()
    );
}

#[test]
fn testMessengerDispatchOnFailureMiddlewareRunsBetweenFlowContextAndDispatchAfterCurrentBus() {
    let container = create_with(messenger(), []);

    let middleware = middleware(&container, "messenger.bus.default");
    let expected = [
        "flow_context",
        "dispatch_on_failure",
        "dispatch_after_current_bus",
    ];
    let expected = expected.map(only_id);
    assert!(middleware.windows(3).any(|window| *window == expected));
}

#[test]
fn testMessengerIdentityStampsUseUuidV7WhenTheUidComponentIsInstalled() {
    let mut container = configured(
        &[&MessengerBundle::bundle()],
        create_container(),
        |file: &ConfigArguments| load(&mut lock(&file.container), messenger_identity_stamps()),
    )
    .unwrap();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_property("middleware", Reference::new(FLOW_CONTEXT));
    container.compile(false).unwrap();

    let foo = container
        .get("foo", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let middleware = foo.as_object().unwrap().property(b"middleware").unwrap();
    let envelope = middleware_of(&middleware)
        .unwrap()
        .handle(
            Envelope::new(dummy_message("Hey"), vec![]),
            &StackMiddleware::default(),
        )
        .unwrap();

    let uuid = Uuid::from_string(message_id(&envelope).unwrap().as_bytes()).unwrap();
    assert_eq!(UuidClass::V7, uuid.class());
}

#[test]
fn testMessengerFlowContextMiddlewareReferencesTheMessageIdGeneratorOptionally() {
    let container = create_with(messenger_identity_stamps(), []);

    assert_eq!(
        (
            "messenger.message_id_generator".to_owned(),
            InvalidBehavior::Null
        ),
        behavior(&container, FLOW_CONTEXT, 1)
    );
}

#[test]
fn testMessengerFlowContextMiddlewareIsSharedByAllBuses() {
    let container = create_with(
        messenger_reject_redelivered_messages_disabled_explicit_bus(),
        messenger_pass(),
    );

    for bus in ["messenger.bus.default", "messenger.bus.commands"] {
        assert!(bus_middleware_ids(&container, bus).contains(&FLOW_CONTEXT.to_owned()));
    }
}

const SEND_FAILED_MESSAGE: &str =
    "messenger.failure.send_failed_message_to_failure_transport_listener";

#[test]
fn testMessengerMultipleFailureTransports() {
    let container = create_with(messenger_multiple_failure_transports(), messenger_pass());

    for name in ["failure_transport_1", "failure_transport_3"] {
        let id = format!("messenger.transport.{name}");
        assert_eq!(
            receiver_tag(name, true, 0),
            tag(&container, &id, "messenger.receiver")
        );
    }

    // transport 2 exists but does not appear in the mapping
    assert!(!container.has_definition("messenger.transport.failure_transport_2"));

    assert_eq!(
        php_array![
            "transport_1" => "@messenger.transport.failure_transport_1",
            "transport_3" => "@messenger.transport.failure_transport_3",
        ],
        located(&container, SEND_FAILED_MESSAGE, 0)
    );
    assert_eq!(
        Value::Array(php_array![
            "transport_1" => "failure_transport_1",
            "transport_3" => "failure_transport_3",
        ]),
        argument(&container, "console.command.messenger_debug", 4)
    );
}

#[test]
fn testItRegistersTheFailedMessageRepository() {
    let container = create_with(
        messenger_multiple_failure_transports_global(),
        messenger_pass(),
    );

    let id = "messenger.failed_message_repository";
    assert_eq!(
        Value::from("failure_transport_global"),
        argument(&container, id, 1)
    );
    assert_eq!(
        owned(&[
            "failure_transport_global",
            "failure_transport_1",
            "failure_transport_3"
        ]),
        keys(&located(&container, id, 0))
    );
}

#[test]
fn testFailedMessagesCommandsGetTheClock() {
    let container = create(messenger_multiple_failure_transports_global());

    for (command, index) in [("retry", 7), ("show", 3), ("remove", 3)] {
        let id = format!("console.command.messenger_failed_messages_{command}");
        assert_eq!(Value::from("@clock"), argument(&container, &id, index));
    }
}

#[test]
fn testTheFailedMessageRepositoryIsRemovedWithoutAnyFailureTransport() {
    let container = create_with(messenger(), messenger_pass());

    assert!(!container.has("messenger.failed_message_repository"));
    assert!(!container.has(FAILED_MESSAGE_REPOSITORY));
}

/// The entries sorted by key: `assertEquals()` does not look at the order.
fn sorted(array: &PhpArray) -> BTreeSet<(String, String)> {
    let text = |value: &Value| {
        value
            .to_php_string()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    keys(array)
        .into_iter()
        .zip(array.values().map(text))
        .collect()
}

#[test]
fn testMessengerMultipleFailureTransportsWithGlobalFailureTransport() {
    let container = create_with(
        messenger_multiple_failure_transports_global(),
        messenger_pass(),
    );

    assert_eq!(
        "messenger.transport.failure_transport_global",
        container
            .get_alias("messenger.failure_transports.default")
            .unwrap()
            .to_string()
    );
    for name in ["failure_transport_1", "failure_transport_3"] {
        let id = format!("messenger.transport.{name}");
        assert_eq!(
            receiver_tag(name, true, 0),
            tag(&container, &id, "messenger.receiver")
        );
    }

    assert_eq!(
        sorted(&php_array![
            "failure_transport_1" => "@messenger.transport.failure_transport_global",
            "failure_transport_3" => "@messenger.transport.failure_transport_global",
            "failure_transport_global" => "@messenger.transport.failure_transport_global",
            "transport_1" => "@messenger.transport.failure_transport_1",
            "transport_2" => "@messenger.transport.failure_transport_global",
            "transport_3" => "@messenger.transport.failure_transport_3",
        ]),
        sorted(&located(&container, SEND_FAILED_MESSAGE, 0))
    );
    assert_eq!(
        Value::Array(php_array![
            "transport_1" => "failure_transport_1",
            "transport_2" => "failure_transport_global",
            "transport_3" => "failure_transport_3",
            "failure_transport_global" => "failure_transport_global",
            "failure_transport_1" => "failure_transport_global",
            "failure_transport_3" => "failure_transport_global",
        ]),
        argument(&container, "console.command.messenger_debug", 4)
    );
}

#[test]
fn testTheOriginalTransportOfAFailureIsTrustedOnlyFromAFailureTransport() {
    let names = php_array![
        "failure_transport_global",
        "failure_transport_1",
        "failure_transport_3"
    ];
    for (config, names) in [
        (messenger_multiple_failure_transports_global(), names),
        (messenger(), PhpArray::new()),
    ] {
        let container = create(config);
        for (id, index) in [
            (
                "messenger.middleware.failed_message_processing_middleware",
                0,
            ),
            ("messenger.middleware.decode_failed_message_middleware", 1),
        ] {
            assert_eq!(Value::Array(names.clone()), argument(&container, id, index));
        }
    }
}

#[test]
fn testMessengerFailureTransportGivenAsServiceId() {
    let container = create(php_array![
        "transports" => php_array![
            "orders" => php_array![
                "dsn" => "in-memory://",
                "failure_transport" => "messenger.transport.failed",
            ],
            "failed" => "in-memory://",
        ],
    ]);

    assert_eq!(
        receiver_tag("failed", true, 0),
        tag(
            &container,
            "messenger.transport.failed",
            "messenger.receiver"
        )
    );
    assert_eq!(
        Value::Array(php_array!["orders" => "failed"]),
        argument(&container, SEND_FAILED_MESSAGE, 2)
    );
}

/// The transport `$name` is made by the transport factory from `$dsn`.
#[track_caller]
fn assert_created(container: &ContainerBuilder, name: &str, dsn: &str) -> PhpArray {
    let transport = definition(container, &format!("messenger.transport.{name}"));
    assert_eq!(
        php_array!["@messenger.transport_factory", "createTransport"],
        plain(transport.factory().as_array().unwrap())
    );
    let arguments = plain(&transport.arguments());
    assert_eq!(3, arguments.len());
    assert_eq!(Some(&Value::from(dsn)), arguments.get(&Key::Int(0)));
    arguments
}

/// Only the first arguments.
fn first(arguments: &PhpArray, count: usize) -> PhpArray {
    arguments
        .iter()
        .take(count)
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

#[test]
fn testMessengerTransports() {
    let container = create(messenger_transports());

    let default = "messenger.transport.default";
    assert_eq!(
        receiver_tag("default", false, 0),
        tag(&container, default, "messenger.receiver")
    );
    assert_eq!(
        Value::from("@.messenger.transport.default.signing_serializer"),
        argument(&container, default, 2)
    );
    assert_eq!(
        Value::from("@messenger.default_serializer"),
        argument(
            &container,
            ".messenger.transport.default.signing_serializer",
            0
        )
    );

    assert_eq!(
        receiver_tag("prioritized", false, 10),
        tag(
            &container,
            "messenger.transport.prioritized",
            "messenger.receiver"
        )
    );

    let arguments = assert_created(
        &container,
        "customised",
        "amqp://localhost/%2f/messages?exchange_name=exchange_name",
    );
    let options = php_array![
        "queue" => php_array!["name" => "Queue"],
        "transport_name" => "customised",
    ];
    assert_eq!(Some(&Value::Array(options)), arguments.get(&Key::Int(1)));
    assert_eq!(
        Some(&Value::from(
            "@.messenger.transport.customised.signing_serializer"
        )),
        arguments.get(&Key::Int(2))
    );
    assert_eq!(
        Value::from("@messenger.transport.native_php_serializer"),
        argument(
            &container,
            ".messenger.transport.customised.signing_serializer",
            0
        )
    );

    assert_created(&container, "redis", "redis://127.0.0.1:6379/messages");
    assert_created(&container, "beanstalkd", "beanstalkd://127.0.0.1:11300");
    assert_created(&container, "schedule", "schedule://default");
    for factory in ["amqp", "redis", "beanstalkd"] {
        assert!(container.has_definition(&format!("messenger.transport.{factory}.factory")));
    }
}

#[test]
fn transports_have_their_strategies_and_locators() {
    let container = create(messenger_transports());

    let retry_strategy = "messenger.retry.multiplier_retry_strategy.customised";
    assert_eq!(
        php_array![10, 7, 3, 100],
        first(&arguments(&container, retry_strategy), 4)
    );

    let cooldown_strategy = "messenger.cooldown.multiplier_cooldown_strategy.customised";
    assert_eq!(
        php_array![3, 500, 3, 30000, 0.1],
        first(&arguments(&container, cooldown_strategy), 5)
    );
    assert_eq!(
        ignored("logger"),
        behavior(&container, cooldown_strategy, 5)
    );
    assert_eq!(
        php_array![php_array!["channel" => "messenger"]],
        tag(&container, cooldown_strategy, "monolog.logger")
    );
    assert_eq!(
        Value::Array(php_array!["customised" => format!("@{cooldown_strategy}")]),
        argument(&container, "messenger.cooldown_strategy_locator", 0)
    );

    let names = [
        "prioritized",
        "beanstalkd",
        "customised",
        "default",
        "failed",
        "redis",
        "schedule",
    ];
    let expected: BTreeSet<_> = names
        .iter()
        .map(|&name| (name.to_owned(), "@messenger.transport.failed".to_owned()))
        .collect();
    assert_eq!(
        expected,
        sorted(&located(&container, SEND_FAILED_MESSAGE, 0))
    );

    let sync_factory = "messenger.transport.sync.factory";
    let failure_transports = argument(&container, SEND_FAILED_MESSAGE, 0);
    assert_eq!(
        php_array![
            "@messenger.routable_message_bus",
            "@messenger.retry_strategy_locator",
            failure_transports,
            "@event_dispatcher",
            "@logger",
        ],
        arguments(&container, sync_factory)
    );
    assert_eq!(ignored("logger"), behavior(&container, sync_factory, 4));

    assert_eq!(
        Value::Array(php_array!["customised" => "@limiter.customised_worker"]),
        argument(&container, "messenger.rate_limiter_locator", 0)
    );
}

#[test]
fn testEachTransportGetsItsConfiguredCooldownStrategy() {
    let container = create(php_array![
        "transports" => php_array![
            "api" => php_array![
                "dsn" => "in-memory://",
                "cooldown_strategy" => "app.cooldown_strategy",
            ],
            "orders" => php_array![
                "dsn" => "in-memory://",
                "outbox" => "in-memory://",
                "cooldown_strategy" => Value::Null,
            ],
        ],
    ]);

    // like the rate limiter, the cooldown strategy paces the consumption of its own transport, so the outbox does not inherit it
    assert_eq!(
        Value::Array(php_array![
            "api" => "@app.cooldown_strategy",
            "orders" => "@messenger.cooldown.multiplier_cooldown_strategy.orders",
        ]),
        argument(&container, "messenger.cooldown_strategy_locator", 0)
    );
    let strategy = "messenger.cooldown.multiplier_cooldown_strategy.orders";
    assert_eq!(
        php_array![5, 1000, 2, 60000, 0.1],
        first(&arguments(&container, strategy), 5)
    );
    assert_eq!(
        Value::from("@messenger.cooldown_strategy_locator"),
        argument(&container, "console.command.messenger_consume_messages", 10)
    );
}

#[test]
fn testCooldownStrategyCanBeTurnedOffByALaterConfiguration() {
    let container = try_create_from_closure(|container| {
        load(
            container,
            php_array![
                "transports" => php_array![
                    "api" => php_array![
                        "dsn" => "in-memory://",
                        "cooldown_strategy" => php_array!["failure_threshold" => 3],
                    ],
                ],
            ],
        )?;
        load(
            container,
            php_array![
                "transports" => php_array!["api" => php_array!["cooldown_strategy" => false]],
            ],
        )
    })
    .unwrap();

    assert_eq!(
        Value::Array(PhpArray::new()),
        argument(&container, "messenger.cooldown_strategy_locator", 0)
    );
    assert!(!container.has_definition("messenger.cooldown.multiplier_cooldown_strategy.api"));
}

#[test]
fn testMessengerTransportCooldownStrategyServiceCannotBeUsedWithOtherOptions() {
    assert_error(
        "InvalidArgumentException",
        "The \"service\" cannot be used along with the other \"cooldown_strategy\" options.",
        php_array![
            "transports" => php_array![
                "api" => php_array![
                    "dsn" => "in-memory://",
                    "cooldown_strategy" => php_array![
                        "service" => "app.cooldown_strategy",
                        "failure_threshold" => 3,
                    ],
                ],
            ],
        ],
    );
}

#[test]
fn testMessengerTransportsThatCanBeInMemoryKeepTheirStateUntilTheEndOfATest() {
    let container = create(php_array![
        "transports" => php_array![
            "memory" => "in-memory://",
            "env" => "%env(MESSENGER_TRANSPORT_DSN)%",
            "amqp" => "amqp://localhost/%2f/messages",
            "sync" => "sync://",
        ],
    ]);

    for (name, kept) in [
        ("memory", true),
        ("env", true),
        ("amqp", false),
        ("sync", false),
    ] {
        let expected = if kept {
            php_array![php_array!["keep" => true]]
        } else {
            PhpArray::new()
        };
        let id = format!("messenger.transport.{name}");
        assert_eq!(
            expected,
            tag(&container, &id, "kernel.test_state"),
            "{name}"
        );
    }
}

/// The serializer of each transport, as `messenger.transport.serializer_locator` has it.
fn serializers(container: &ContainerBuilder) -> PhpArray {
    let serializers = argument(container, "messenger.transport.serializer_locator", 0);
    serializers.as_array().unwrap().clone()
}

#[test]
fn testMessengerClaimCheckSerializer() {
    let container = create(messenger_claim_check());

    let id = ".messenger.transport.async.claim_check_serializer";
    assert_eq!(
        Value::from(format!("@{id}")),
        argument(&container, "messenger.transport.async", 2)
    );
    assert_eq!(
        Some("Symfony\\Component\\Messenger\\Transport\\Serialization\\ClaimCheckSerializer"),
        definition(&container, id).class().as_deref()
    );
    assert_eq!(
        php_array![
            "@.messenger.transport.async.signing_serializer",
            "@app.claim_check_pool",
            200_000,
        ],
        first(&arguments(&container, id), 3)
    );
    assert_eq!(
        Value::from("@messenger.default_serializer"),
        argument(
            &container,
            ".messenger.transport.async.signing_serializer",
            0
        )
    );
    assert_eq!(
        Some(&Value::from(format!("@{id}"))),
        serializers(&container).get(&"async".into())
    );
}

#[test]
fn testMessengerTransportsThatSignEveryMessage() {
    let mut container = create(messenger_sign());

    for (name, inner_id, accept_unverified) in [
        ("async", "messenger.default_serializer", Some(false)),
        (
            "failed",
            "messenger.transport.symfony_serializer",
            Some(true),
        ),
        ("plain", "messenger.default_serializer", None),
    ] {
        let id = format!(".messenger.transport.{name}.signing_serializer");
        let serializer = definition(&container, &id);
        assert_eq!(Some(SIGNING_SERIALIZER), serializer.class().as_deref());
        assert_eq!(
            Value::from(format!("@{inner_id}")),
            argument(&container, &id, 0)
        );
        if let Some(accept_unverified) = accept_unverified {
            assert_eq!(Value::Null, serializer.factory());
            assert_eq!(Value::Bool(accept_unverified), argument(&container, &id, 3));
        } else {
            assert_eq!(
                Value::Array(php_array![SIGNING_SERIALIZER, "forMessageTypes"]),
                serializer.factory()
            );
        }
    }

    let tags = container
        .find_tagged_service_ids("messenger.receiver", false)
        .unwrap();
    let sign = |name: &str| {
        let tags = tags.get(&format!("messenger.transport.{name}")).unwrap();
        let tag = tags.get(&Key::Int(0)).and_then(Value::as_array).unwrap();
        tag.get(&"sign".into()).cloned()
    };
    assert_eq!(Some(Value::Bool(true)), sign("async"));
    assert_eq!(Some(Value::Bool(true)), sign("failed"));
    assert_eq!(None, sign("plain"));

    let claim_check = ".messenger.transport.async.claim_check_serializer";
    assert_eq!(
        Value::from("@.messenger.transport.async.signing_serializer"),
        argument(&container, claim_check, 0)
    );
    let serializers = serializers(&container);
    assert_eq!(
        Some(&Value::from(format!("@{claim_check}"))),
        serializers.get(&"async".into())
    );
    for name in ["failed", "plain"] {
        let serializer = Value::from(format!("@.messenger.transport.{name}.signing_serializer"));
        assert_eq!(Some(&serializer), serializers.get(&name.into()));
        assert_eq!(
            serializer,
            argument(&container, &format!("messenger.transport.{name}"), 2)
        );
    }
}

/// The transport signs every message, and whether it accepts messages
/// that are not verified.
#[track_caller]
fn assert_signs(container: &ContainerBuilder, name: &str, accept_unverified: bool) {
    let id = format!(".messenger.transport.{name}.signing_serializer");
    assert_eq!(Value::Null, definition(container, &id).factory(), "{name}");
    assert_eq!(
        Value::Bool(accept_unverified),
        argument(container, &id, 3),
        "{name}"
    );
}

#[rstest]
#[case::global(php_array![
    "failure_transport" => "failed",
    "transports" => php_array![
        "async" => php_array!["dsn" => "in-memory:///", "sign" => true],
        "plain" => "in-memory:///",
        "failed" => php_array!["dsn" => "in-memory:///", "sign" => true],
    ],
])]
#[case::per_transport(php_array![
    "transports" => php_array![
        "plain" => php_array!["dsn" => "in-memory:///", "failure_transport" => "failed"],
        "failed" => php_array!["dsn" => "in-memory:///", "sign" => true],
    ],
])]
fn testMessengerFailureTransportThatSignsEveryMessageAcceptsTheUnverifiedMessagesOfTheTransportsItServes(
    #[case] config: PhpArray,
) {
    assert_signs(&create(config), "failed", true);
}

#[test]
fn testMessengerTransportsThatSignEveryMessageAcceptUnverifiedMessagesWhenUsedAsFailureTransports()
{
    let container = create(php_array![
        "failure_transport" => "failed",
        "transports" => php_array![
            "async" => php_array![
                "dsn" => "in-memory:///",
                "sign" => true,
                "failure_transport" => "failed_async",
            ],
            "plain" => php_array!["dsn" => "in-memory:///", "sign" => true],
            "failed" => php_array!["dsn" => "in-memory:///", "sign" => true],
            "failed_async" => php_array!["dsn" => "in-memory:///", "sign" => true],
        ],
    ]);

    for (name, accept_unverified) in [
        ("async", false),
        ("plain", false),
        ("failed", true),
        ("failed_async", true),
    ] {
        assert_signs(&container, name, accept_unverified);
    }
}

#[rstest]
#[case::global(php_array![
    "failure_transport" => "failed",
    "transports" => php_array![
        "async" => php_array!["dsn" => "in-memory:///", "sign" => true],
        "failed" => "in-memory:///",
    ],
])]
#[case::per_transport(php_array![
    "transports" => php_array![
        "async" => php_array![
            "dsn" => "in-memory:///",
            "sign" => true,
            "failure_transport" => "failed",
        ],
        "failed" => "in-memory:///",
    ],
])]
fn testMessengerTransportThatSignsEveryMessageNeedsAFailureTransportThatDoesToo(
    #[case] config: PhpArray,
) {
    assert_error(
        LOGIC_EXCEPTION,
        "Invalid Messenger configuration: the \"async\" transport signs every message, so its failure transport \"failed\" must sign every message too.",
        config,
    );
}

#[test]
fn testMessengerTransportThatSignsEveryMessageCanHaveAFailureTransportOfItsOwn() {
    let container = create(php_array![
        "failure_transport" => "failed",
        "transports" => php_array![
            "async" => php_array![
                "dsn" => "in-memory:///",
                "sign" => true,
                "failure_transport" => "failed_signed",
            ],
            "plain" => "in-memory:///",
            "failed" => "in-memory:///",
            "failed_signed" => php_array![
                "dsn" => "in-memory:///",
                "sign" => true,
                "failure_transport" => "failed_signed",
            ],
        ],
    ]);

    assert_signs(&container, "failed_signed", true);
}

#[test]
fn testMessengerOutboxOfATransportThatSignsEveryMessageMustSignToo() {
    assert_error(
        LOGIC_EXCEPTION,
        "Invalid Messenger configuration: the \"orders\" transport signs every message, so its outbox \"outbox\" must sign every message too.",
        php_array![
            "transports" => php_array![
                "orders" => php_array![
                    "dsn" => "in-memory:///",
                    "sign" => true,
                    "outbox" => "outbox",
                ],
                "outbox" => "in-memory:///",
            ],
        ],
    );
}

#[test]
fn testMessengerOutboxThatSignsEveryMessageCanServeATransportThatDoesNot() {
    let container = create(php_array![
        "transports" => php_array![
            "orders" => php_array!["dsn" => "in-memory:///", "outbox" => "outbox"],
            "outbox" => php_array!["dsn" => "in-memory:///", "sign" => true],
        ],
    ]);

    assert!(container.has_definition(".messenger.transport.orders.outbox_sender"));
}

/// The senders that `messenger.senders_locator` finds.
fn senders(container: &ContainerBuilder) -> PhpArray {
    located(container, "messenger.senders_locator", 1)
}

const ORDERS_OUTBOX_SENDER: &str = ".messenger.transport.orders.outbox_sender";

#[test]
fn testMessengerOutbox() {
    let container = create(messenger_outbox());

    assert_eq!(
        Some("Symfony\\Component\\Messenger\\Transport\\Sender\\OutboxSender"),
        definition(&container, ORDERS_OUTBOX_SENDER)
            .class()
            .as_deref()
    );
    assert_eq!(
        php_array![
            "@messenger.transport.orders",
            "@messenger.transport.outbox",
            "orders",
            "outbox",
            "failed",
        ],
        arguments(&container, ORDERS_OUTBOX_SENDER)
    );

    let senders = senders(&container);
    let sender = Value::from(format!("@{ORDERS_OUTBOX_SENDER}"));
    assert_eq!(Some(&sender), senders.get(&"orders".into()));
    assert_eq!(
        Some(&sender),
        senders.get(&"messenger.transport.orders".into())
    );
    assert_eq!(
        Some(&Value::from("@messenger.transport.outbox")),
        senders.get(&"outbox".into())
    );
    assert_eq!(
        argument(&container, "messenger.senders_locator", 1),
        argument(
            &container,
            "messenger.retry.send_failed_message_for_retry_listener",
            0
        )
    );

    let arguments = assert_created(&container, "orders", "amqp://localhost/%2f/orders");
    assert_eq!(
        Some(&Value::Array(php_array!["transport_name" => "orders"])),
        arguments.get(&Key::Int(1))
    );
    assert_eq!(
        receiver_tag("orders", false, 0),
        tag(
            &container,
            "messenger.transport.orders",
            "messenger.receiver"
        )
    );
}

#[test]
fn testMessengerInbox() {
    let container = create(messenger_inbox());

    let orders_inbox = ".messenger.transport.orders.inbox";
    assert_eq!(
        Some(DOCTRINE_INBOX),
        definition(&container, orders_inbox).class().as_deref()
    );
    assert_eq!(
        php_array!["@database_connection", "messenger_inbox", 604_800],
        arguments(&container, orders_inbox)
    );
    assert_eq!(
        php_array!["@doctrine.dbal.billing_connection", "billing_inbox", 86400],
        arguments(&container, ".messenger.transport.invoices.inbox")
    );

    let inbox_middleware = "messenger.middleware.inbox";
    assert_eq!(
        Some("Symfony\\Component\\Messenger\\Middleware\\InboxMiddleware"),
        definition(&container, inbox_middleware).class().as_deref()
    );
    assert_eq!(
        php_array![
            "orders" => format!("@{orders_inbox}"),
            "invoices" => "@.messenger.transport.invoices.inbox",
        ],
        located(&container, inbox_middleware, 0)
    );
    assert_eq!(
        Value::Array(php_array!["failed", "failed_invoices"]),
        argument(&container, inbox_middleware, 1)
    );

    assert_eq!(
        php_array!["@messenger.senders_locator", "@messenger.middleware.inbox"],
        arguments(
            &container,
            "messenger.middleware.dispatch_after_current_bus"
        )
    );
    assert_eq!(
        argument(&container, inbox_middleware, 0),
        argument(&container, "console.command.messenger_setup_transports", 2)
    );

    let ids = middleware_ids(&container, "messenger.bus.default");
    assert_eq!(
        ["send_message", "inbox", "chain", "handle_message"],
        ids[ids.len() - 4..]
    );
}

#[test]
fn testMessengerInboxDoctrineSchemaListener() {
    let container = create(messenger_inbox());

    let id = "messenger.inbox.doctrine_schema_listener";
    assert_eq!(
        Some(INBOX_SCHEMA_LISTENER),
        definition(&container, id).class().as_deref()
    );
    let inboxes = IteratorArgument::from_value(&raw_argument(&container, id, 0)).unwrap();
    assert_eq!(
        php_array![
            "@.messenger.transport.orders.inbox",
            "@.messenger.transport.invoices.inbox"
        ],
        plain(&inboxes.values())
    );
    assert_eq!(
        php_array![php_array!["event" => "postGenerateSchema"]],
        tag(&container, id, "doctrine.event_listener")
    );
}

#[test]
fn testMessengerInboxNeedsIdentityStamps() {
    assert_error(
        LOGIC_EXCEPTION,
        "Invalid Messenger configuration: the inbox of the \"orders\" transport records messages by id, enable the \"identity_stamps\" option.",
        php_array![
            "transports" => php_array![
                "orders" => php_array!["dsn" => "in-memory:///", "inbox" => true],
            ],
        ],
    );
}

#[test]
fn testMessengerWithoutInbox() {
    let container = create(messenger_outbox());

    assert!(!container.has_definition("messenger.middleware.inbox"));
    assert!(!container.has_definition("messenger.inbox.doctrine_schema_listener"));
    assert_eq!(
        PhpArray::new(),
        arguments(
            &container,
            "messenger.middleware.dispatch_after_current_bus"
        )
    );
    let ids = middleware_ids(&container, "messenger.bus.default");
    assert!(!ids.contains(&"inbox".to_owned()));
}

/// The value under `$key`.
#[track_caller]
fn entry(array: &Value, key: &str) -> Value {
    array.as_array().unwrap().get(&key.into()).unwrap().clone()
}

#[test]
fn testMessengerOutboxDsn() {
    let container = create(php_array![
        "failure_transport" => "failed",
        "transports" => php_array![
            "orders" => php_array![
                "dsn" => "amqp://localhost/%2f/orders",
                "outbox" => "doctrine://default?queue_name=outbox",
            ],
            "failed" => "doctrine://default?queue_name=failed",
        ],
    ]);

    let arguments_of_outbox = assert_created(
        &container,
        "orders.outbox",
        "doctrine://default?queue_name=outbox",
    );
    assert_eq!(
        Some(&Value::Array(
            php_array!["transport_name" => "orders.outbox"]
        )),
        arguments_of_outbox.get(&Key::Int(1))
    );
    assert_eq!(
        receiver_tag("orders.outbox", false, 0),
        tag(
            &container,
            "messenger.transport.orders.outbox",
            "messenger.receiver"
        )
    );
    assert_eq!(
        php_array![
            "@messenger.transport.orders",
            "@messenger.transport.orders.outbox",
            "orders",
            "orders.outbox",
            "failed",
        ],
        arguments(&container, ORDERS_OUTBOX_SENDER)
    );

    let senders = senders(&container);
    assert_eq!(
        Some(&Value::from(format!("@{ORDERS_OUTBOX_SENDER}"))),
        senders.get(&"orders".into())
    );
    assert_eq!(
        Some(&Value::from("@messenger.transport.orders.outbox")),
        senders.get(&"orders.outbox".into())
    );
    let retry_strategies = argument(&container, "messenger.retry_strategy_locator", 0);
    assert_eq!(
        Value::from("@messenger.retry.multiplier_retry_strategy.orders.outbox"),
        entry(&retry_strategies, "orders.outbox")
    );
    assert_eq!(
        Value::Array(php_array![
            "orders" => "failed",
            "failed" => "failed",
            "orders.outbox" => "failed",
        ]),
        argument(&container, SEND_FAILED_MESSAGE, 2)
    );
}

#[test]
fn testMessengerOutboxDsnSignsRetriesAndFailsLikeTheTransportItServes() {
    let container = create(php_array![
        "transports" => php_array![
            "orders" => php_array![
                "dsn" => "in-memory://",
                "outbox" => "in-memory://",
                "serializer" => "app.interop_serializer",
                "sign" => true,
                "failure_transport" => "orders_failed",
                "retry_strategy" => php_array!["max_retries" => 7],
            ],
            "orders_failed" => php_array!["dsn" => "in-memory://", "sign" => true],
        ],
    ]);

    let serializer = ".messenger.transport.orders.outbox.signing_serializer";
    assert_eq!(
        Value::from("@messenger.default_serializer"),
        argument(&container, serializer, 0)
    );
    assert_eq!(Value::Null, definition(&container, serializer).factory());
    let retry_strategy = "messenger.retry.multiplier_retry_strategy.orders.outbox";
    assert_eq!(Value::Int(7), argument(&container, retry_strategy, 0));
    assert_eq!(
        Value::from("orders_failed"),
        argument(&container, ORDERS_OUTBOX_SENDER, 4)
    );
    assert_eq!(
        Value::from("orders_failed"),
        entry(
            &argument(&container, SEND_FAILED_MESSAGE, 2),
            "orders.outbox"
        )
    );
}

#[test]
fn testMessengerOutboxDsnFromAnEnvVar() {
    let mut container = create(php_array![
        "transports" => php_array![
            "orders" => php_array!["dsn" => "in-memory://", "outbox" => "%env(OUTBOX_DSN)%"],
        ],
    ]);

    let outbox = "messenger.transport.orders.outbox";
    let dsn = argument(&container, outbox, 0);
    let format = EnvFormat::Sprintf("%%env(%s)%%".to_owned());
    assert_eq!(
        Value::from("%env(OUTBOX_DSN)%"),
        container
            .resolve_env_placeholders(dsn, &format, None)
            .unwrap()
    );
    assert_eq!(
        php_array![php_array!["keep" => true]],
        tag(&container, outbox, "kernel.test_state")
    );
    assert_eq!(
        Value::from("orders.outbox"),
        argument(&container, ORDERS_OUTBOX_SENDER, 3)
    );
}

#[test]
fn testMessengerOutboxDsnCannotCreateAConfiguredTransport() {
    assert_error(
        LOGIC_EXCEPTION,
        "Invalid Messenger configuration: the outbox DSN of the \"orders\" transport cannot create the \"orders.outbox\" transport, which is configured already.",
        php_array![
            "transports" => php_array![
                "orders" => php_array!["dsn" => "in-memory:///", "outbox" => "in-memory:///"],
                "orders.outbox" => "in-memory:///",
            ],
        ],
    );
}

#[test]
fn testMessengerOutboxMustBeAConfiguredTransportOrADsn() {
    assert_error(
        LOGIC_EXCEPTION,
        "Invalid Messenger configuration: the outbox \"missing\" of the \"orders\" transport is neither a configured transport nor a DSN.",
        php_array![
            "transports" => php_array![
                "orders" => php_array!["dsn" => "in-memory:///", "outbox" => "missing"],
            ],
        ],
    );
}

#[test]
fn testMessengerOutboxCannotBeTheTransportItself() {
    assert_error(
        LOGIC_EXCEPTION,
        "Invalid Messenger configuration: the \"orders\" transport cannot be its own outbox.",
        php_array![
            "transports" => php_array![
                "orders" => php_array!["dsn" => "in-memory:///", "outbox" => "orders"],
            ],
        ],
    );
}

/// The senders of `DummyMessage`, and the senders that can be found.
#[track_caller]
fn assert_routing(container: &ContainerBuilder) {
    let mapping = argument(container, "messenger.senders_locator", 0);
    assert_eq!(
        Value::Array(php_array!["amqp", "messenger.transport.audit"]),
        entry(&mapping, DUMMY_MESSAGE)
    );
    assert_eq!(
        php_array![
            "amqp" => "@messenger.transport.amqp",
            "audit" => "@messenger.transport.audit",
            "messenger.transport.amqp" => "@messenger.transport.amqp",
            "messenger.transport.audit" => "@messenger.transport.audit",
        ],
        senders(container)
    );
}

/// What `f` gives, with `expectUserDeprecationMessage()`.
#[track_caller]
fn deprecated<T>(message: &str, f: impl FnOnce() -> T) -> T {
    let (result, deprecations) = collect(f);
    let seen = |d: &symfony_deprecation_contracts::Deprecation| {
        String::from_utf8_lossy(&d.message).into_owned()
    };
    let messages: Vec<_> = deprecations.iter().map(seen).collect();
    assert!(messages.contains(&message.to_owned()), "{messages:?}");
    result
}

#[test]
fn testLegacyMessengerRouting() {
    let container = deprecated(SENDERS_DEPRECATION, || {
        create(messenger_routing_legacy_senders())
    });

    assert_routing(&container);
}

#[test]
fn testMessengerRouting() {
    assert_routing(&create(messenger_routing()));
}

#[test]
fn testMessengerRoutingWithLeadingBackslash() {
    let container = create(php_array![
        "transports" => php_array!["async" => "in-memory://"],
        "routing" => php_array![
            format!("\\{DUMMY_MESSAGE}") => "async",
            "Symfony\\*" => "async",
        ],
    ]);

    assert_eq!(
        Value::Array(php_array![
            DUMMY_MESSAGE => php_array!["async"],
            "Symfony\\*" => php_array!["async"],
        ]),
        argument(&container, "messenger.senders_locator", 0)
    );
}

#[test]
fn testMessengerRoutingSingle() {
    let container = create(messenger_routing_single());

    let mapping = argument(&container, "messenger.senders_locator", 0);
    assert_eq!(
        Value::Array(php_array!["amqp"]),
        entry(&mapping, DUMMY_MESSAGE)
    );
}

#[test]
fn testAsMessageAutoconfigurationUsesResourceTag() {
    let definition = autoconfigure(AS_MESSAGE, php_array!["transport" => php_array!["async"]]);

    assert_eq!(
        php_array![php_array![
            "transport" => php_array!["async"],
            "serializedTypeName" => Value::Null,
            "serializedTypeNameAliases" => PhpArray::new(),
        ],],
        definition.tag("messenger.message")
    );
    assert_eq!(
        php_array![php_array!["source" => "by tag \"messenger.message\""]],
        definition.tag("container.excluded")
    );
}

const SYMFONY_SERIALIZER: &str = "messenger.transport.symfony_serializer";

#[test]
fn testMessengerTransportConfiguration() {
    let container = create(messenger_transport());

    assert_eq!(
        SYMFONY_SERIALIZER,
        container
            .get_alias("messenger.default_serializer")
            .unwrap()
            .to_string()
    );
    assert_eq!(
        php_array!["@serializer", "csv", php_array!["enable_max_depth" => true]],
        first(&arguments(&container, SYMFONY_SERIALIZER), 3)
    );
}

#[test]
fn testMessengerInteropSerializer() {
    let container = create(messenger_transport());

    let id = "messenger.transport.interop_serializer";
    assert_eq!(
        Some("Symfony\\Component\\Messenger\\Transport\\Serialization\\InteropSerializer"),
        definition(&container, id).class().as_deref()
    );
    assert_eq!(
        php_array![format!("@{SYMFONY_SERIALIZER}"), Value::Null],
        first(&arguments(&container, id), 2)
    );
    let mappers = IteratorArgument::from_value(&raw_argument(&container, id, 2)).unwrap();
    assert_eq!(
        Some("messenger.stamp_header_mapper"),
        mappers.tag().as_deref()
    );

    let identity = "messenger.stamp_header_mapper.identity";
    assert_eq!(
        Some("Symfony\\Component\\Messenger\\Transport\\Serialization\\IdentityStampHeaderMapper"),
        definition(&container, identity).class().as_deref()
    );
    let empty_tag = php_array![PhpArray::new()];
    assert_eq!(
        empty_tag,
        tag(&container, identity, "messenger.stamp_header_mapper")
    );
    let autoconfigured = container.get_autoconfigured_instanceof();
    assert_eq!(
        php_array!["messenger.stamp_header_mapper" => empty_tag],
        autoconfigured
            .get(STAMP_HEADER_MAPPER_INTERFACE)
            .unwrap()
            .tags()
    );

    let container = create(messenger_multiple_buses());
    assert!(!container.has_definition(id));
    assert!(!container.has_definition(identity));
}

#[test]
fn testMessengerTransportSerializerConfiguration() {
    let container = create(messenger_transport_serializer());

    assert_eq!(
        php_array!["@serializer.api", "json", PhpArray::new()],
        first(&arguments(&container, SYMFONY_SERIALIZER), 3)
    );
}

#[test]
fn testDeduplicationUsesTheDefaultLockFactory() {
    let container = create(messenger());

    for id in DEDUPLICATION_SERVICES {
        assert_eq!(
            Value::from("@lock.factory"),
            argument(&container, id, 0),
            "{id}"
        );
        assert!(
            definition(&container, id).has_tag("container.remove_if_missing"),
            "{id}"
        );
    }
}

#[test]
fn testDeduplicationUsesTheConfiguredLockFactory() {
    // Fixtures/messenger_deduplication_lock_factory.php
    let container = create(php_array![
        "deduplication" => php_array!["lock_factory" => "lock.dedup.factory"],
    ]);

    for id in DEDUPLICATION_SERVICES {
        assert_eq!(
            Value::from("@lock.dedup.factory"),
            argument(&container, id, 0),
            "{id}"
        );
        assert!(
            !definition(&container, id).has_tag("container.remove_if_missing"),
            "{id}"
        );
    }
}

/// The default middleware of the bus, with `extra` before `send_message`.
fn default_middleware(bus: &str, extra: Option<PhpArray>) -> Vec<Value> {
    let with_arguments = |id: &str, arguments: PhpArray| {
        Value::Array(php_array!["id" => id, "arguments" => arguments])
    };
    let mut middleware = vec![
        only_id("add_default_stamps_middleware"),
        with_arguments("add_bus_name_stamp_middleware", php_array![bus]),
        only_id("reject_redelivered_message_middleware"),
        only_id("decode_failed_message_middleware"),
        only_id("flow_context"),
        only_id("dispatch_on_failure"),
        only_id("dispatch_after_current_bus"),
        only_id("failed_message_processing_middleware"),
        only_id("deduplicate_middleware"),
    ];
    middleware.extend(extra.map(Value::Array));
    middleware.extend([
        with_arguments("send_message", php_array![true]),
        only_id("chain"),
        with_arguments("handle_message", php_array!["index_1" => false]),
    ]);
    middleware
}

#[track_caller]
fn assert_bus(container: &ContainerBuilder, bus: &str, expected: &[Value]) {
    assert!(container.has(bus));
    assert_eq!(Value::Array(PhpArray::new()), argument(container, bus, 0));
    assert_eq!(expected, middleware(container, bus));
}

#[test]
fn testMessengerWithAddBusNameStampMiddleware() {
    let container = create(messenger_bus_name_stamp());

    let expected = php_array![
        php_array![
            "id" => "add_bus_name_stamp_middleware",
            "arguments" => php_array!["messenger.bus.commands"],
        ],
        php_array!["id" => "send_message", "arguments" => PhpArray::new()],
        php_array!["id" => "handle_message", "arguments" => PhpArray::new()],
    ];
    let expected: Vec<_> = expected.values().cloned().collect();
    assert_bus(&container, "messenger.bus.commands", &expected);

    let bus = "messenger.bus.events";
    assert_bus(&container, bus, &default_middleware(bus, None));
}

#[test]
fn testMessengerBusMessages() {
    let container = create(php_array![
        "default_bus" => "command.bus",
        "buses" => php_array![
            "command.bus" => php_array!["messages" => DUMMY_MESSAGE],
            "event.bus" => PhpArray::new(),
        ],
    ]);

    let arguments_of_bus = arguments(&container, "command.bus");
    assert_eq!(
        Some(&Value::Array(php_array![DUMMY_MESSAGE])),
        arguments_of_bus.get(&"$messageTypes".into())
    );
    assert_eq!(
        php_array![PhpArray::new()],
        arguments(&container, "event.bus")
    );
}

#[test]
fn testMessengerBusMessagesMustExist() {
    assert_error(
        LOGIC_EXCEPTION,
        "Invalid Messenger configuration: the class or interface \"App\\Missing\" listed in the \"messages\" of the \"command.bus\" bus does not exist.",
        php_array!["buses" => php_array!["command.bus" => php_array!["messages" => "App\\Missing"]]],
    );
}

#[test]
fn testMessengerWithMultipleBuses() {
    let container = create(messenger_multiple_buses());

    let commands = "messenger.bus.commands";
    assert_bus(&container, commands, &default_middleware(commands, None));

    let events = "messenger.bus.events";
    let with_factory = php_array![
        "id" => "with_factory",
        "arguments" => php_array!["foo", true, php_array!["bar" => "baz"]],
    ];
    assert_bus(
        &container,
        events,
        &default_middleware(events, Some(with_factory)),
    );

    let expected = php_array![
        php_array!["id" => "send_message", "arguments" => PhpArray::new()],
        php_array!["id" => "handle_message", "arguments" => PhpArray::new()],
    ];
    let expected: Vec<_> = expected.values().cloned().collect();
    assert_bus(&container, "messenger.bus.queries", &expected);

    assert_eq!(
        commands,
        container
            .get_alias("messenger.default_bus")
            .unwrap()
            .to_string()
    );
}

#[test]
fn testMessengerMiddlewareFactoryErroneousFormat() {
    assert_error(
        "InvalidArgumentException",
        "Invalid middleware at path \"messenger\": a map with a single factory id as key and its arguments as value was expected, {\"foo\":[\"qux\"],\"bar\":[\"baz\"]} given.",
        messenger_middleware_factory_erroneous_format(),
    );
}

#[test]
fn testMessengerInvalidTransportRouting() {
    assert_error(
        LOGIC_EXCEPTION,
        "Invalid Messenger routing configuration: invalid namespace \"Symfony\\*\\DummyMessage\" wildcard.",
        messenger_routing_invalid_wildcard(),
    );
}

#[test]
fn testMessengerInvalidWildcardRouting() {
    assert_error(
        LOGIC_EXCEPTION,
        "Invalid Messenger routing configuration: the \"Symfony\\Component\\Messenger\\Tests\\Fixtures\\DummyMessage\" class is being routed to a sender called \"invalid\". This is not a valid transport or service id.",
        messenger_routing_invalid_transport(),
    );
}

/// The container of the signing tests, with this `routing`.
fn create_signed(routing: PhpArray) -> ContainerBuilder {
    try_create_from_closure(move |container| {
        container.register("signed_handler", Some("stdClass"))?.add_tag(
            "messenger.message_handler",
            php_array!["handles" => DUMMY_MESSAGE, "sign" => true],
        );
        load(
            container,
            php_array![
                "transports" => php_array!["async" => php_array!["dsn" => "in-memory://"]],
                "routing" => routing.clone(),
                "buses" => php_array![
                    "message_bus" => php_array!["default_middleware" => php_array!["enabled" => true]],
                ],
            ],
        )
    })
    .unwrap()
}

#[track_caller]
fn assert_signing_wiring(container: &ContainerBuilder) {
    let serializer = ".messenger.transport.async.signing_serializer";
    assert_eq!(
        Value::from(format!("@{serializer}")),
        argument(container, "messenger.transport.async", 2)
    );
    assert_eq!(
        Value::from("@messenger.default_serializer"),
        argument(container, serializer, 0)
    );
    assert!(container.has_definition("message_bus"));
    assert_eq!(
        "message_bus",
        container
            .get_alias("messenger.default_bus")
            .unwrap()
            .to_string()
    );
}

#[test]
fn testLegacyMessengerSigningSerializerWiring() {
    let container = deprecated(SENDERS_DEPRECATION, || {
        let senders = php_array!["senders" => php_array!["async"]];
        create_signed(php_array![DUMMY_MESSAGE => senders])
    });

    assert_signing_wiring(&container);
}

#[test]
fn testMessengerSigningSerializerWiring() {
    assert_signing_wiring(&create_signed(
        php_array![DUMMY_MESSAGE => php_array!["async"]],
    ));
}

#[test]
fn testMessengerSigningSerializerWiringForUnroutedMessages() {
    assert_signing_wiring(&create_signed(PhpArray::new()));
}

const MESSAGE_TYPES: &str = ".messenger.signing_serializer.message_types";

#[test]
fn testMessengerRedispatchMessageRequiresSignature() {
    let container = create_with(
        php_array![
            "transports" => php_array!["async" => php_array!["dsn" => "in-memory://"]],
        ],
        messenger_pass(),
    );

    let types = argument(&container, MESSAGE_TYPES, 2);
    let redispatch = Value::from("Symfony\\Component\\Messenger\\Message\\RedispatchMessage");
    assert!(
        types
            .as_array()
            .unwrap()
            .values()
            .any(|class| *class == redispatch)
    );
}

#[test]
fn testMessengerSigningSecretDefaultsToTheKernelSecret() {
    let container = create(PhpArray::new());

    let key = Value::from("@.messenger.signing_serializer.lazy_signing_key");
    assert_eq!(key, argument(&container, "messenger.signing_serializer", 1));
    assert_eq!(key, argument(&container, MESSAGE_TYPES, 1));
    let secret = argument(&container, ".messenger.signing_serializer.signing_key", 0);
    let secrets: Vec<_> = secret.as_array().unwrap().values().collect();
    assert_eq!(1, secrets.len());
    assert_eq!(
        Some("kernel.secret"),
        Parameter::from_value(secrets[0]).map(Parameter::id)
    );
}

#[test]
fn testMessengerSigningSecrets() {
    let container = create(php_array![
        "serializer" => php_array!["signing_secret" => php_array!["new", "old"]],
        "transports" => php_array![
            "async" => php_array!["dsn" => "in-memory://", "sign" => true],
            "plain" => "in-memory://",
        ],
    ]);

    for name in ["async", "plain"] {
        let id = format!(".messenger.transport.{name}.signing_serializer");
        assert_eq!(
            Value::Array(php_array!["new", "old"]),
            argument(&container, &id, 1)
        );
    }
}
