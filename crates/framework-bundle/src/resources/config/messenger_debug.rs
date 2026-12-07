//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\messenger_debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/messenger_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("data_collector.messenger"),
            Some("Symfony\\Component\\Messenger\\DataCollector\\MessengerDataCollector"),
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/messenger.html.twig",
                "id" => "messenger",
                "priority" => 100,
            ],
        )?;

    Ok(())
}
