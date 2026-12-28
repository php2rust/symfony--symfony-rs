//! The service definitions of `Resources/config/scheduler.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Resources/config/scheduler.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, param, service, tagged_locator,
};

const DEBUG_COMMAND: &str = "Symfony\\Component\\Scheduler\\Command\\DebugCommand";
const DISPATCH_SCHEDULER_EVENT_LISTENER: &str =
    "Symfony\\Component\\Scheduler\\EventListener\\DispatchSchedulerEventListener";
const SCHEDULER_TRANSPORT_FACTORY: &str =
    "Symfony\\Component\\Scheduler\\Messenger\\SchedulerTransportFactory";
const SCHEDULER_TRIGGER_NORMALIZER: &str =
    "Symfony\\Component\\Scheduler\\Messenger\\Serializer\\Normalizer\\SchedulerTriggerNormalizer";
const SERVICE_CALL_MESSAGE_HANDLER: &str =
    "Symfony\\Component\\Scheduler\\Messenger\\ServiceCallMessageHandler";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("cache.scheduler"), None)?
        .parent("cache.app")?
        .private()?
        .tag("cache.pool", PhpArray::new())?
        .tag("kernel.test_state", php_array!["method" => "clear"])?;
    services
        .set(
            Some("scheduler.messenger.service_call_message_handler"),
            Some(SERVICE_CALL_MESSAGE_HANDLER),
        )?
        .args(php_array![tagged_locator(
            "scheduler.task",
            None,
            PhpArray::new(),
            true
        )])?
        .tag("messenger.message_handler", php_array!["sign" => true])?;
    services
        .set(
            Some("scheduler.messenger_transport_factory"),
            Some(SCHEDULER_TRANSPORT_FACTORY),
        )?
        .args(php_array![
            tagged_locator(
                "scheduler.schedule_provider",
                Some("name"),
                PhpArray::new(),
                true
            ),
            service("clock"),
            param(".scheduler.use_messenger_routing")
        ])?
        .tag("messenger.transport_factory", PhpArray::new())?;
    services
        .set(
            Some("scheduler.event_listener"),
            Some(DISPATCH_SCHEDULER_EVENT_LISTENER),
        )?
        .args(php_array![
            tagged_locator(
                "scheduler.schedule_provider",
                Some("name"),
                PhpArray::new(),
                true
            ),
            service("event_dispatcher"),
            service("messenger.receiver_locator")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("serializer.normalizer.scheduler_trigger"),
            Some(SCHEDULER_TRIGGER_NORMALIZER),
        )?
        .tag(
            "serializer.normalizer",
            php_array!["built_in" => true, "priority" => -880],
        )?;
    services
        .set(Some("console.command.scheduler_debug"), Some(DEBUG_COMMAND))?
        .args(php_array![
            tagged_locator(
                "scheduler.schedule_provider",
                Some("name"),
                PhpArray::new(),
                true
            ),
            service("clock")
        ])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
