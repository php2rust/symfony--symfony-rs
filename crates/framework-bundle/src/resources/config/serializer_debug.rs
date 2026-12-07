//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\serializer_debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/serializer_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::php_array;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("debug.serializer"),
            Some("Symfony\\Component\\Serializer\\Debug\\TraceableSerializer"),
        )?
        .decorate(Some("serializer"), None, 0, InvalidBehavior::Exception)?
        .args(php_array![
            service("debug.serializer.inner"),
            service("serializer.data_collector"),
            "default",
        ])?;
    services
        .set(
            Some("serializer.data_collector"),
            Some("Symfony\\Component\\Serializer\\DataCollector\\SerializerDataCollector"),
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/serializer.html.twig",
                "id" => "serializer",
            ],
        )?;

    Ok(())
}
