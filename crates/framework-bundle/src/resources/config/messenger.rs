//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\messenger.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/messenger.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, service, service_closure, tagged_iterator,
};
use symfony_dependency_injection::reference::Parameter;

/// `return static function (ContainerConfigurator $container) { ... }`;
/// `lazy_string` is `class_exists(LazyString::class)`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator, lazy_string: bool) -> Result<()> {
    let services = container.services()?;
    // Asynchronous
    services
        .set(
            Some("messenger.senders_locator"),
            Some("Symfony\\Component\\Messenger\\Transport\\Sender\\SendersLocator"),
        )?
        .args(php_array![
            abstract_arg("per message senders map"),
            abstract_arg("senders service locator"),
        ])?;
    services
        .set(
            Some("messenger.middleware.send_message"),
            Some("Symfony\\Component\\Messenger\\Middleware\\SendMessageMiddleware"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service("messenger.senders_locator"),
            service("event_dispatcher"),
        ])?
        .call(
            "setLogger",
            php_array![service("logger").ignore_on_invalid()],
            false,
        )?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    // Message encoding/decoding
    services
        .set(
            Some("messenger.transport.symfony_serializer"),
            Some("Symfony\\Component\\Messenger\\Transport\\Serialization\\Serializer"),
        )?
        .args(php_array![
            service("serializer"),
            abstract_arg("format"),
            abstract_arg("context"),
            abstract_arg("message type to serialized type map"),
        ])?;
    services
        .set(Some("serializer.normalizer.flatten_exception"), Some("Symfony\\Component\\Messenger\\Transport\\Serialization\\Normalizer\\FlattenExceptionNormalizer"))?
        .tag("serializer.normalizer", php_array!["built_in" => true, "priority" => -880])?;
    services.set(
        Some(".messenger.transport.native_php_serializer"),
        Some("Symfony\\Component\\Messenger\\Transport\\Serialization\\PhpSerializer"),
    )?;
    services
        .set(
            Some("messenger.transport.native_php_serializer"),
            Some("Symfony\\Component\\Messenger\\Transport\\Serialization\\PhpSerializer"),
        )?
        .factory("current")?
        .args(php_array![php_array![service(
            ".messenger.transport.native_php_serializer"
        ),],])?;
    services.alias(
        "messenger.default_serializer",
        "messenger.transport.native_php_serializer",
    )?;
    services.alias(
        "Symfony\\Component\\Messenger\\Transport\\Serialization\\SerializerInterface",
        "messenger.default_serializer",
    )?;
    services
        .set(
            Some("messenger.signing_serializer"),
            Some("Symfony\\Component\\Messenger\\Transport\\Serialization\\SigningSerializer"),
        )?
        .r#abstract(true)?
        .args(php_array![
            service(".inner"),
            inline_service(Some("string"))
                // wrap the signing key in a lazy string to prevent a hard dependency on the kernel.secret parameter
                .factory(if lazy_string {
                    Value::from(php_array![
                        "Symfony\\Component\\String\\LazyString",
                        "fromCallable",
                    ])
                } else {
                    Value::from("current")
                })?
                .args(php_array![if lazy_string {
                    Value::from(service_closure(".messenger.signing_serializer.signing_key"))
                } else {
                    Value::from(php_array![Value::from(Parameter::new("kernel.secret")),])
                },])?,
            abstract_arg("message types to serializers"), // read and replaced by MessengerPass
        ])?;
    services
        .set(
            Some(".messenger.signing_serializer.signing_key"),
            Some("string"),
        )?
        .factory("current")?
        .args(php_array![php_array![Value::from(Parameter::new(
            "kernel.secret"
        ))],])?;
    // Middleware
    services
        .set(
            Some("messenger.middleware.handle_message"),
            Some("Symfony\\Component\\Messenger\\Middleware\\HandleMessageMiddleware"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("bus handler resolver"),
            false,
            service("clock").null_on_invalid(),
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
            Some("Symfony\\Component\\Messenger\\Middleware\\DeduplicateMiddleware"),
        )?
        .args(php_array![service("lock.factory")])?;
    services.set(
        Some("messenger.middleware.add_default_stamps_middleware"),
        Some("Symfony\\Component\\Messenger\\Middleware\\AddDefaultStampsMiddleware"),
    )?;
    services
        .set(
            Some("messenger.middleware.add_bus_name_stamp_middleware"),
            Some("Symfony\\Component\\Messenger\\Middleware\\AddBusNameStampMiddleware"),
        )?
        .r#abstract(true)?;
    services.set(
        Some("messenger.middleware.dispatch_after_current_bus"),
        Some("Symfony\\Component\\Messenger\\Middleware\\DispatchAfterCurrentBusMiddleware"),
    )?;
    services
        .set(
            Some("messenger.middleware.validation"),
            Some("Symfony\\Component\\Messenger\\Middleware\\ValidationMiddleware"),
        )?
        .args(php_array![service("validator")])?;
    services.set(
        Some("messenger.middleware.reject_redelivered_message_middleware"),
        Some("Symfony\\Component\\Messenger\\Middleware\\RejectRedeliveredMessageMiddleware"),
    )?;
    services.set(
        Some("messenger.middleware.failed_message_processing_middleware"),
        Some("Symfony\\Component\\Messenger\\Middleware\\FailedMessageProcessingMiddleware"),
    )?;
    services
        .set(
            Some("messenger.transport.serializer_locator"),
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;
    services
        .set(
            Some("messenger.middleware.decode_failed_message_middleware"),
            Some("Symfony\\Component\\Messenger\\Middleware\\DecodeFailedMessageMiddleware"),
        )?
        .args(php_array![service(
            "messenger.transport.serializer_locator"
        )])?;
    services
        .set(
            Some("messenger.middleware.traceable"),
            Some("Symfony\\Component\\Messenger\\Middleware\\TraceableMiddleware"),
        )?
        .r#abstract(true)?
        .args(php_array![service("debug.stopwatch")])?;
    services
        .set(
            Some("messenger.middleware.router_context"),
            Some("Symfony\\Component\\Messenger\\Middleware\\RouterContextMiddleware"),
        )?
        .args(php_array![service("router")])?;
    // Discovery
    services
        .set(
            Some("messenger.receiver_locator"),
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;
    // Transports
    services
        .set(
            Some("messenger.transport_factory"),
            Some("Symfony\\Component\\Messenger\\Transport\\TransportFactory"),
        )?
        .args(php_array![tagged_iterator(
            "messenger.transport_factory",
            None,
            PhpArray::new(),
            true
        ),])?;
    services.set(
        Some("messenger.transport.amqp.factory"),
        Some("Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpTransportFactory"),
    )?;
    services.set(
        Some("messenger.transport.redis.factory"),
        Some("Symfony\\Component\\Messenger\\Bridge\\Redis\\Transport\\RedisTransportFactory"),
    )?;
    services
        .set(
            Some("messenger.transport.sync.factory"),
            Some("Symfony\\Component\\Messenger\\Transport\\Sync\\SyncTransportFactory"),
        )?
        .args(php_array![service("messenger.routable_message_bus")])?
        .tag("messenger.transport_factory", PhpArray::new())?;
    services
        .set(
            Some("messenger.transport.in_memory.factory"),
            Some("Symfony\\Component\\Messenger\\Transport\\InMemory\\InMemoryTransportFactory"),
        )?
        .args(php_array![service("clock").null_on_invalid()])?
        .tag("messenger.transport_factory", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(Some("messenger.transport.sqs.factory"), Some("Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsTransportFactory"))?
        .args(php_array![service("logger").ignore_on_invalid()])?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(Some("messenger.transport.beanstalkd.factory"), Some("Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdTransportFactory"))?;
    // retry
    services
        .set(
            Some("messenger.retry_strategy_locator"),
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;
    services
        .set(
            Some("messenger.retry.abstract_multiplier_retry_strategy"),
            Some("Symfony\\Component\\Messenger\\Retry\\MultiplierRetryStrategy"),
        )?
        .r#abstract(true)?
        .args(php_array![
            abstract_arg("max retries"),
            abstract_arg("delay ms"),
            abstract_arg("multiplier"),
            abstract_arg("max delay ms"),
            abstract_arg("jitter"),
        ])?;
    // rate limiter
    services
        .set(
            Some("messenger.rate_limiter_locator"),
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )?
        .args(php_array![PhpArray::new()])?
        .tag("container.service_locator", PhpArray::new())?;
    // worker event listener
    services
        .set(
            Some("messenger.retry.send_failed_message_for_retry_listener"),
            Some("Symfony\\Component\\Messenger\\EventListener\\SendFailedMessageForRetryListener"),
        )?
        .args(php_array![
            abstract_arg("senders service locator"),
            service("messenger.retry_strategy_locator"),
            service("logger").ignore_on_invalid(),
            service("event_dispatcher"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("messenger.failure.add_error_details_stamp_listener"),
            Some("Symfony\\Component\\Messenger\\EventListener\\AddErrorDetailsStampListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("messenger.failure.release_deduplication_lock_on_failure_listener"), Some("Symfony\\Component\\Messenger\\EventListener\\ReleaseDeduplicationLockOnFailureListener"))?
        .args(php_array![service("lock.factory")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("messenger.failure.send_failed_message_to_failure_transport_listener"), Some("Symfony\\Component\\Messenger\\EventListener\\SendFailedMessageToFailureTransportListener"))?
        .args(php_array![
            abstract_arg("failure transports"),
            service("logger").ignore_on_invalid(),
            abstract_arg("failure transports by name"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(
            Some("messenger.listener.dispatch_pcntl_signal_listener"),
            Some("Symfony\\Component\\Messenger\\EventListener\\DispatchPcntlSignalListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("messenger.listener.stop_worker_on_restart_signal_listener"),
            Some("Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnRestartSignalListener"),
        )?
        .args(php_array![
            service("cache.messenger.restart_workers_signal"),
            service("logger").ignore_on_invalid(),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "messenger"])?;
    services
        .set(Some("messenger.listener.stop_worker_on_stop_exception_listener"), Some("Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnCustomStopExceptionListener"))?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("messenger.listener.reset_services"),
            Some("Symfony\\Component\\Messenger\\EventListener\\ResetServicesListener"),
        )?
        .args(php_array![service("services_resetter")])?;
    services
        .set(
            Some("messenger.listener.reset_memory_usage"),
            Some("Symfony\\Component\\Messenger\\EventListener\\ResetMemoryUsageListener"),
        )?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("messenger.routable_message_bus"),
            Some("Symfony\\Component\\Messenger\\RoutableMessageBus"),
        )?
        .args(php_array![
            abstract_arg("message bus locator"),
            service("messenger.default_bus"),
        ])?;
    services
        .set(
            Some("messenger.redispatch_message_handler"),
            Some("Symfony\\Component\\Messenger\\Handler\\RedispatchMessageHandler"),
        )?
        .args(php_array![service("messenger.default_bus")])?
        .tag("messenger.message_handler", php_array!["sign" => true])?;

    Ok(())
}
