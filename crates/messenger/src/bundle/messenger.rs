//! The service definitions of `Resources/config/messenger.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Resources/config/messenger.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service, service_closure, tagged_iterator,
};
use symfony_dependency_injection::{Parameter, Result};

const ADD_BUS_NAME_STAMP_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\AddBusNameStampMiddleware";
const ADD_DEFAULT_STAMPS_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\AddDefaultStampsMiddleware";
const ADD_ERROR_DETAILS_STAMP_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\AddErrorDetailsStampListener";
const AMAZON_SQS_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsTransportFactory";
const AMP_SQL_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Bridge\\AmpSql\\Transport\\AmpSqlTransportFactory";
const AMQP_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpTransportFactory";
const BEANSTALKD_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdTransportFactory";
const CHAIN_MIDDLEWARE: &str = "Symfony\\Component\\Messenger\\Middleware\\ChainMiddleware";
const DECODE_FAILED_MESSAGE_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\DecodeFailedMessageMiddleware";
const DEDUPLICATE_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\DeduplicateMiddleware";
const DISPATCH_AFTER_CURRENT_BUS_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\DispatchAfterCurrentBusMiddleware";
const DISPATCH_ON_FAILURE_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\DispatchOnFailureListener";
const DISPATCH_ON_FAILURE_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\DispatchOnFailureMiddleware";
const DISPATCH_PCNTL_SIGNAL_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\DispatchPcntlSignalListener";
const FAILED_MESSAGE_PROCESSING_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\FailedMessageProcessingMiddleware";
const FAILED_MESSAGE_REPOSITORY: &str =
    "Symfony\\Component\\Messenger\\Failure\\FailedMessageRepository";
const FLATTEN_EXCEPTION_NORMALIZER: &str = "Symfony\\Component\\Messenger\\Transport\\Serialization\\Normalizer\\FlattenExceptionNormalizer";
const FLOW_CONTEXT_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\FlowContextMiddleware";
const HANDLE_MESSAGE_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\HandleMessageMiddleware";
const IDENTITY_STAMP_HEADER_MAPPER: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\IdentityStampHeaderMapper";
const INBOX_MIDDLEWARE: &str = "Symfony\\Component\\Messenger\\Middleware\\InboxMiddleware";
const INTEROP_SERIALIZER: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\InteropSerializer";
const IN_MEMORY_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Transport\\InMemory\\InMemoryTransportFactory";
const LAZY_STRING: &str = "Symfony\\Component\\String\\LazyString";
const LOGGING_MIDDLEWARE: &str = "Symfony\\Component\\Messenger\\Middleware\\LoggingMiddleware";
const MESSAGE_STAMP_NORMALIZER: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\Normalizer\\MessageStampNormalizer";
const MONGO_DB_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Transport\\MongoDbTransportFactory";
const MULTIPLIER_RETRY_STRATEGY: &str =
    "Symfony\\Component\\Messenger\\Retry\\MultiplierRetryStrategy";
const PHP_SERIALIZER: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\PhpSerializer";
const REDISPATCH_MESSAGE_HANDLER: &str =
    "Symfony\\Component\\Messenger\\Handler\\RedispatchMessageHandler";
const REDIS_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Bridge\\Redis\\Transport\\RedisTransportFactory";
const REJECT_REDELIVERED_MESSAGE_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\RejectRedeliveredMessageMiddleware";
const RELEASE_DEDUPLICATION_LOCK_ON_FAILURE_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\ReleaseDeduplicationLockOnFailureListener";
const RESET_MEMORY_USAGE_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\ResetMemoryUsageListener";
const RESET_SERVICES_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\ResetServicesListener";
const ROUTABLE_MESSAGE_BUS: &str = "Symfony\\Component\\Messenger\\RoutableMessageBus";
const ROUTER_CONTEXT_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\RouterContextMiddleware";
const SENDERS_LOCATOR: &str = "Symfony\\Component\\Messenger\\Transport\\Sender\\SendersLocator";
const SEND_FAILED_MESSAGE_FOR_RETRY_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\SendFailedMessageForRetryListener";
const SEND_FAILED_MESSAGE_TO_FAILURE_TRANSPORT_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\SendFailedMessageToFailureTransportListener";
const SEND_MESSAGE_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\SendMessageMiddleware";
const SERIALIZER: &str = "Symfony\\Component\\Messenger\\Transport\\Serialization\\Serializer";
const SERIALIZER_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\SerializerInterface";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const SIGNING_SERIALIZER: &str =
    "Symfony\\Component\\Messenger\\Transport\\Serialization\\SigningSerializer";
const STOP_WORKER_ON_CUSTOM_STOP_EXCEPTION_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnCustomStopExceptionListener";
const STOP_WORKER_ON_RESTART_SIGNAL_LISTENER: &str =
    "Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnRestartSignalListener";
const SYNC_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Messenger\\Transport\\Sync\\SyncTransportFactory";
const TRACEABLE_MIDDLEWARE: &str = "Symfony\\Component\\Messenger\\Middleware\\TraceableMiddleware";
const TRANSPORT_FACTORY: &str = "Symfony\\Component\\Messenger\\Transport\\TransportFactory";
const UUID: &str = "Symfony\\Component\\Uid\\Uuid";
const VALIDATION_MIDDLEWARE: &str =
    "Symfony\\Component\\Messenger\\Middleware\\ValidationMiddleware";
const WORKER_RESTARTER: &str = "Symfony\\Component\\Messenger\\WorkerRestarter";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("messenger.senders_locator"), Some(SENDERS_LOCATOR))?
        .args(php_array![
            abstract_arg("per message senders map"),
            abstract_arg("senders service locator")
        ])?;
    services
        .set(
            Some("messenger.middleware.send_message"),
            Some(SEND_MESSAGE_MIDDLEWARE),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("messenger.senders_locator"),
            service("event_dispatcher")
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("messenger.transport.symfony_serializer"),
            Some(SERIALIZER),
        )?
        .args(php_array![
            service("serializer"),
            abstract_arg("format"),
            abstract_arg("context"),
            abstract_arg("message type to serialized type map")
        ])?;
    services
        .set(
            Some("messenger.transport.interop_serializer"),
            Some(INTEROP_SERIALIZER),
        )?
        .args(php_array![
            service("messenger.transport.symfony_serializer"),
            Value::Null,
            tagged_iterator("messenger.stamp_header_mapper", None, PhpArray::new(), true)
        ])?;
    services
        .set(
            Some("messenger.stamp_header_mapper.identity"),
            Some(IDENTITY_STAMP_HEADER_MAPPER),
        )?
        .tag("messenger.stamp_header_mapper", PhpArray::new())?;
    services
        .set(
            Some("serializer.normalizer.flatten_exception"),
            Some(FLATTEN_EXCEPTION_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -880],
        )?;
    services
        .set(
            Some("serializer.normalizer.message_stamp"),
            Some(MESSAGE_STAMP_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -880],
        )?;
    services.set(
        Some(".messenger.transport.native_php_serializer"),
        Some(PHP_SERIALIZER),
    )?;
    services
        .set(
            Some("messenger.transport.native_php_serializer"),
            Some(PHP_SERIALIZER),
        )?
        .factory("current")?
        .args(php_array![php_array![service(
            ".messenger.transport.native_php_serializer"
        )]])?;
    services.alias(
        "messenger.default_serializer",
        "messenger.transport.native_php_serializer",
    )?;
    services.alias(SERIALIZER_INTERFACE, "messenger.default_serializer")?;
    services
        .set(
            Some("messenger.signing_serializer"),
            Some(SIGNING_SERIALIZER),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("the serializer of the transport"),
            service(".messenger.signing_serializer.lazy_signing_key"),
            "sha256",
            false
        ])?;
    services
        .set(
            Some(".messenger.signing_serializer.message_types"),
            Some(SIGNING_SERIALIZER),
        )?
        .r#abstract(true)?
        .factory(php_array![SIGNING_SERIALIZER, "forMessageTypes"])?
        .args(php_array![
            abstract_arg("the serializer of the transport"),
            service(".messenger.signing_serializer.lazy_signing_key"),
            abstract_arg("message types that require a signature"),
            "sha256"
        ])?;
    services
        .set(
            Some(".messenger.signing_serializer.lazy_signing_key"),
            Some("string"),
        )?
        .factory(php_array![LAZY_STRING, "fromCallable"])?
        .args(php_array![service_closure(
            ".messenger.signing_serializer.signing_key"
        )])?;
    services
        .set(
            Some(".messenger.signing_serializer.signing_key"),
            Some("string"),
        )?
        .factory("current")?
        .args(php_array![php_array![Parameter::new("kernel.secret")]])?;
    services
        .set(
            Some("messenger.middleware.handle_message"),
            Some(HANDLE_MESSAGE_MIDDLEWARE),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("bus handler resolver"),
            false,
            service("clock").null_on_invalid(),
            service("event_dispatcher")
        ])?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?;
    services
        .set(
            Some("messenger.middleware.deduplicate_middleware"),
            Some(DEDUPLICATE_MIDDLEWARE),
        )?
        .args(php_array![service("lock.factory")])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "lock.factory"],
        )?;
    services.set(
        Some("messenger.middleware.add_default_stamps_middleware"),
        Some(ADD_DEFAULT_STAMPS_MIDDLEWARE),
    )?;
    services
        .set(
            Some("messenger.middleware.add_bus_name_stamp_middleware"),
            Some(ADD_BUS_NAME_STAMP_MIDDLEWARE),
        )?
        .r#abstract(true)?;
    services
        .set(Some("messenger.message_id_generator"), Some("Closure"))?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![UUID, "v7"]])?;
    services
        .set(
            Some("messenger.middleware.flow_context"),
            Some(FLOW_CONTEXT_MIDDLEWARE),
        )?
        .args(php_array![
            false,
            service("messenger.message_id_generator").null_on_invalid()
        ])?;
    services.set(
        Some("messenger.middleware.dispatch_after_current_bus"),
        Some(DISPATCH_AFTER_CURRENT_BUS_MIDDLEWARE),
    )?;
    services
        .set(Some("messenger.middleware.inbox"), Some(INBOX_MIDDLEWARE))?
        .args(php_array![
            abstract_arg("inboxes, by transport name"),
            abstract_arg("failure transport names"),
            service("logger").ignore_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(Some("messenger.middleware.chain"), Some(CHAIN_MIDDLEWARE))?
        .args(php_array![
            service("messenger.routable_message_bus"),
            service("messenger.senders_locator")
        ])?;
    services
        .set(
            Some("messenger.middleware.dispatch_on_failure"),
            Some(DISPATCH_ON_FAILURE_MIDDLEWARE),
        )?
        .args(php_array![
            service("messenger.routable_message_bus"),
            service("logger").ignore_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("messenger.middleware.validation"),
            Some(VALIDATION_MIDDLEWARE),
        )?
        .args(php_array![service("validator")])?;
    services.set(
        Some("messenger.middleware.reject_redelivered_message_middleware"),
        Some(REJECT_REDELIVERED_MESSAGE_MIDDLEWARE),
    )?;
    services
        .set(
            Some("messenger.middleware.failed_message_processing_middleware"),
            Some(FAILED_MESSAGE_PROCESSING_MIDDLEWARE),
        )?
        .args(php_array![abstract_arg("failure transport names")])?;
    services
        .set(
            Some("messenger.transport.serializer_locator"),
            Some(SERVICE_LOCATOR),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;
    services
        .set(
            Some("messenger.middleware.decode_failed_message_middleware"),
            Some(DECODE_FAILED_MESSAGE_MIDDLEWARE),
        )?
        .args(php_array![
            service("messenger.transport.serializer_locator"),
            abstract_arg("failure transport names")
        ])?;
    services
        .set(
            Some("messenger.middleware.traceable"),
            Some(TRACEABLE_MIDDLEWARE),
        )?
        .r#abstract(true)?
        .args(php_array![service("debug.stopwatch")])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "debug.stopwatch"],
        )?;
    services
        .set(
            Some("messenger.middleware.router_context"),
            Some(ROUTER_CONTEXT_MIDDLEWARE),
        )?
        .args(php_array![service("router")])?;
    services
        .set(
            Some("messenger.middleware.logging"),
            Some(LOGGING_MIDDLEWARE),
        )?
        .args(php_array![service("logger"), service("clock")])?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(Some("messenger.receiver_locator"), Some(SERVICE_LOCATOR))?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;
    services
        .set(Some("messenger.transport_factory"), Some(TRANSPORT_FACTORY))?
        .args(php_array![tagged_iterator(
            "messenger.transport_factory",
            None,
            PhpArray::new(),
            true
        )])?;
    services.set(
        Some("messenger.transport.amqp.factory"),
        Some(AMQP_TRANSPORT_FACTORY),
    )?;
    services.set(
        Some("messenger.transport.amp_sql.factory"),
        Some(AMP_SQL_TRANSPORT_FACTORY),
    )?;
    services.set(
        Some("messenger.transport.redis.factory"),
        Some(REDIS_TRANSPORT_FACTORY),
    )?;
    services
        .set(
            Some("messenger.transport.sync.factory"),
            Some(SYNC_TRANSPORT_FACTORY),
        )?
        .args(php_array![
            service("messenger.routable_message_bus"),
            service("messenger.retry_strategy_locator"),
            abstract_arg("failure transports by transport name"),
            service("event_dispatcher"),
            service("logger").ignore_on_invalid()
        ])?
        .tag("messenger.transport_factory", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("messenger.transport.in_memory.factory"),
            Some(IN_MEMORY_TRANSPORT_FACTORY),
        )?
        .args(php_array![service("clock").null_on_invalid()])?
        .tag("messenger.transport_factory", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("messenger.transport.sqs.factory"),
            Some(AMAZON_SQS_TRANSPORT_FACTORY),
        )?
        .args(php_array![service("logger").ignore_on_invalid()])?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services.set(
        Some("messenger.transport.beanstalkd.factory"),
        Some(BEANSTALKD_TRANSPORT_FACTORY),
    )?;
    services
        .set(
            Some("messenger.transport.mongodb.factory"),
            Some(MONGO_DB_TRANSPORT_FACTORY),
        )?
        .args(php_array![service("clock")])?;
    services
        .set(
            Some("messenger.retry_strategy_locator"),
            Some(SERVICE_LOCATOR),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;
    services
        .set(
            Some("messenger.retry.abstract_multiplier_retry_strategy"),
            Some(MULTIPLIER_RETRY_STRATEGY),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("max retries"),
            abstract_arg("delay ms"),
            abstract_arg("multiplier"),
            abstract_arg("max delay ms"),
            abstract_arg("jitter")
        ])?;
    services
        .set(
            Some("messenger.cooldown_strategy_locator"),
            Some(SERVICE_LOCATOR),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;
    services
        .set(
            Some("messenger.rate_limiter_locator"),
            Some(SERVICE_LOCATOR),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;
    services
        .set(
            Some("messenger.retry.send_failed_message_for_retry_listener"),
            Some(SEND_FAILED_MESSAGE_FOR_RETRY_LISTENER),
        )?
        .args(php_array![
            abstract_arg("senders service locator"),
            service("messenger.retry_strategy_locator"),
            service("logger").ignore_on_invalid(),
            service("event_dispatcher")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("messenger.failure.add_error_details_stamp_listener"),
            Some(ADD_ERROR_DETAILS_STAMP_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("messenger.failure.release_deduplication_lock_on_failure_listener"),
            Some(RELEASE_DEDUPLICATION_LOCK_ON_FAILURE_LISTENER),
        )?
        .args(php_array![service("lock.factory")])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "lock.factory"],
        )?;
    services
        .set(
            Some("messenger.failure.send_failed_message_to_failure_transport_listener"),
            Some(SEND_FAILED_MESSAGE_TO_FAILURE_TRANSPORT_LISTENER),
        )?
        .args(php_array![
            abstract_arg("failure transports"),
            service("logger").ignore_on_invalid(),
            abstract_arg("failure transports by name")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("messenger.failure.dispatch_on_failure_listener"),
            Some(DISPATCH_ON_FAILURE_LISTENER),
        )?
        .args(php_array![
            service("messenger.routable_message_bus"),
            service("logger").ignore_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("messenger.listener.dispatch_pcntl_signal_listener"),
            Some(DISPATCH_PCNTL_SIGNAL_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("cache.messenger.restart_workers_signal"), None)?
        .parent("cache.app")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.app"],
        )?;
    services
        .set(Some("messenger.worker_restarter"), Some(WORKER_RESTARTER))?
        .args(php_array![service(
            "cache.messenger.restart_workers_signal"
        )])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.messenger.restart_workers_signal"],
        )?;
    services.alias(WORKER_RESTARTER, "messenger.worker_restarter")?;
    services
        .set(
            Some("messenger.listener.stop_worker_on_restart_signal_listener"),
            Some(STOP_WORKER_ON_RESTART_SIGNAL_LISTENER),
        )?
        .args(php_array![
            service("cache.messenger.restart_workers_signal"),
            service("logger").ignore_on_invalid()
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "cache.messenger.restart_workers_signal"],
        )?;
    services
        .set(
            Some("messenger.listener.stop_worker_on_stop_exception_listener"),
            Some(STOP_WORKER_ON_CUSTOM_STOP_EXCEPTION_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("messenger.listener.reset_services"),
            Some(RESET_SERVICES_LISTENER),
        )?
        .args(php_array![service("services_resetter")])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "console.command.messenger_consume_messages"],
        )?;
    services
        .set(
            Some("messenger.listener.reset_memory_usage"),
            Some(RESET_MEMORY_USAGE_LISTENER),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("messenger.routable_message_bus"),
            Some(ROUTABLE_MESSAGE_BUS),
        )?
        .public()?
        .args(php_array![
            abstract_arg("message bus locator"),
            service("messenger.default_bus")
        ])?;
    services
        .set(
            Some("messenger.redispatch_message_handler"),
            Some(REDISPATCH_MESSAGE_HANDLER),
        )?
        .args(php_array![service("messenger.default_bus")])?
        .tag("messenger.message_handler", php_array!["sign" => true])?;
    services
        .set(
            Some("messenger.failed_message_repository"),
            Some(FAILED_MESSAGE_REPOSITORY),
        )?
        .args(php_array![
            abstract_arg("Failure transports"),
            abstract_arg("Default failure transport name"),
            service(".messenger.transport.native_php_serializer").null_on_invalid(),
            service("messenger.routable_message_bus")
        ])?;
    services.alias(
        FAILED_MESSAGE_REPOSITORY,
        "messenger.failed_message_repository",
    )?;

    Ok(())
}
