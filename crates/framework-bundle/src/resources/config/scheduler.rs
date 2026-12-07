//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\scheduler.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/scheduler.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, service, tagged_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("scheduler.messenger.service_call_message_handler"),
            Some("Symfony\\Component\\Scheduler\\Messenger\\ServiceCallMessageHandler"),
        )?
        .args(php_array![tagged_locator(
            "scheduler.task",
            None,
            PhpArray::new(),
            true
        ),])?
        .tag("messenger.message_handler", php_array!["sign" => true])?;
    services
        .set(
            Some("scheduler.messenger_transport_factory"),
            Some("Symfony\\Component\\Scheduler\\Messenger\\SchedulerTransportFactory"),
        )?
        .args(php_array![
            tagged_locator(
                "scheduler.schedule_provider",
                Some("name"),
                PhpArray::new(),
                true
            ),
            service("clock"),
        ])?
        .tag("messenger.transport_factory", PhpArray::new())?;
    services
        .set(
            Some("scheduler.event_listener"),
            Some("Symfony\\Component\\Scheduler\\EventListener\\DispatchSchedulerEventListener"),
        )?
        .args(php_array![
            tagged_locator(
                "scheduler.schedule_provider",
                Some("name"),
                PhpArray::new(),
                true
            ),
            service("event_dispatcher"),
            service("messenger.receiver_locator"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("serializer.normalizer.scheduler_trigger"), Some("Symfony\\Component\\Scheduler\\Messenger\\Serializer\\Normalizer\\SchedulerTriggerNormalizer"))?
        .tag("serializer.normalizer", php_array!["built_in" => true, "priority" => -880])?;

    Ok(())
}
