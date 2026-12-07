//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\http_client_debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/http_client_debug.php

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
            Some("data_collector.http_client"),
            Some("Symfony\\Component\\HttpClient\\DataCollector\\HttpClientDataCollector"),
        )?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/http_client.html.twig",
                "id" => "http_client",
                "priority" => 250,
            ],
        )?;

    Ok(())
}
