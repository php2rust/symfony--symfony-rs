//! The service definitions of `Resources/config/serializer_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Resources/config/serializer_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::{InvalidBehavior, Result};

const SERIALIZER_DATA_COLLECTOR: &str =
    "Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector";
const TRACEABLE_SERIALIZER: &str = "Symfony\\Component\\Serializer\\Debug\\TraceableSerializer";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("debug.serializer"), Some(TRACEABLE_SERIALIZER))?
        .decorate(Some("serializer"), None, 0, InvalidBehavior::Exception)?
        .args(php_array![
            service("debug.serializer.inner"),
            service("serializer.data_collector"),
            "default"
        ])?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "profiler"],
        )?;
    services.set(Some("serializer.data_collector"), Some(SERIALIZER_DATA_COLLECTOR))?.tag("data_collector", php_array!["template" => "@WebProfiler/Collector/serializer.html.twig", "id" => "serializer"])?.tag("container.remove_if_missing", php_array!["service" => "profiler"])?;

    Ok(())
}
