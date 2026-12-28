//! The service definitions of `Resources/config/messenger_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Resources/config/messenger_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

const MESSENGER_DATA_COLLECTOR: &str =
    "Symfony\\Component\\Messenger\\DataCollector\\MessengerDataCollector";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(Some("data_collector.messenger"), Some(MESSENGER_DATA_COLLECTOR))?.tag("data_collector", php_array!["template" => "@WebProfiler/Collector/messenger.html.twig", "id" => "messenger", "priority" => 100])?.tag("container.remove_if_missing", php_array!["service" => "profiler"])?;

    Ok(())
}
