//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\form_debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/form_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, inline_service, service,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("form.resolved_type_factory"), Some("Symfony\\Component\\Form\\Extension\\DataCollector\\Proxy\\ResolvedTypeFactoryDataCollectorProxy"))?
        .args(php_array![
            inline_service(Some("Symfony\\Component\\Form\\ResolvedFormTypeFactory")),
            service("data_collector.form"),
        ])?;
    services
        .set(Some("form.type_extension.form.data_collector"), Some("Symfony\\Component\\Form\\Extension\\DataCollector\\Type\\DataCollectorTypeExtension"))?
        .args(php_array![service("data_collector.form")])?
        .tag("form.type_extension", PhpArray::new())?;
    services.set(
        Some("data_collector.form.extractor"),
        Some("Symfony\\Component\\Form\\Extension\\DataCollector\\FormDataExtractor"),
    )?;
    services
        .set(
            Some("data_collector.form"),
            Some("Symfony\\Component\\Form\\Extension\\DataCollector\\FormDataCollector"),
        )?
        .args(php_array![service("data_collector.form.extractor")])?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/form.html.twig",
                "id" => "form",
                "priority" => 310,
            ],
        )?;

    Ok(())
}
