//! The service definitions of `Resources/config/key_management_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Resources/config/key_management_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, abstract_arg};

const KEY_MANAGEMENT_DATA_COLLECTOR: &str =
    "Symfony\\Component\\KeyManagement\\DataCollector\\KeyManagementDataCollector";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(Some("key_management.data_collector"), Some(KEY_MANAGEMENT_DATA_COLLECTOR))?.args(php_array![abstract_arg("names of the configured clients")])?.tag("data_collector", php_array!["template" => "@WebProfiler/Collector/key_management.html.twig", "id" => "key_management"])?.tag("container.remove_if_missing", php_array!["service" => "profiler"])?;

    Ok(())
}
