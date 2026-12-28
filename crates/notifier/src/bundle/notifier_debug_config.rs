//! The service definitions of `Resources/config/notifier_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Resources/config/notifier_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const NOTIFICATION_DATA_COLLECTOR: &str =
    "Symfony\\Component\\Notifier\\DataCollector\\NotificationDataCollector";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(Some("notifier.data_collector"), Some(NOTIFICATION_DATA_COLLECTOR))?.args(php_array![service("notifier.notification_logger_listener")])?.tag("data_collector", php_array!["template" => "@WebProfiler/Collector/notifier.html.twig", "id" => "notifier"])?.tag("container.remove_if_missing", php_array!["service" => "profiler"])?;

    Ok(())
}
