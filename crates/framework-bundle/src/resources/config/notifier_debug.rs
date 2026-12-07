//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\notifier_debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/notifier_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("notifier.data_collector"),
            Some("Symfony\\Component\\Notifier\\DataCollector\\NotificationDataCollector"),
        )?
        .args(php_array![service("notifier.notification_logger_listener")])?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/notifier.html.twig",
                "id" => "notifier",
            ],
        )?;

    Ok(())
}
