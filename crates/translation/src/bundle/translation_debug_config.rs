//! The service definitions of `Resources/config/translation_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Resources/config/translation_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const DATA_COLLECTOR_TRANSLATOR: &str = "Symfony\\Component\\Translation\\DataCollectorTranslator";
const TRANSLATION_DATA_COLLECTOR: &str =
    "Symfony\\Component\\Translation\\DataCollector\\TranslationDataCollector";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("translator.data_collector"),
            Some(DATA_COLLECTOR_TRANSLATOR),
        )?
        .args(php_array![service("translator.data_collector.inner")])?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "profiler"],
        )?;
    services.set(Some("data_collector.translation"), Some(TRANSLATION_DATA_COLLECTOR))?.args(php_array![service("translator.data_collector")])?.tag("data_collector", php_array!["template" => "@WebProfiler/Collector/translation.html.twig", "id" => "translation", "priority" => 275])?.tag("container.remove_if_missing", php_array!["service" => "profiler"])?;

    Ok(())
}
