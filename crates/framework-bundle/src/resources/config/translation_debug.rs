//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\translation_debug.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/translation_debug.php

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
            Some("translator.data_collector"),
            Some("Symfony\\Component\\Translation\\DataCollectorTranslator"),
        )?
        .args(php_array![service("translator.data_collector.inner")])?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        )?;
    services
        .set(
            Some("data_collector.translation"),
            Some("Symfony\\Component\\Translation\\DataCollector\\TranslationDataCollector"),
        )?
        .args(php_array![service("translator.data_collector")])?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/translation.html.twig",
                "id" => "translation",
                "priority" => 275,
            ],
        )?;

    Ok(())
}
