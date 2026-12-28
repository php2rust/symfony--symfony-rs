//! The service definitions of `Resources/config/mailer_debug.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Resources/config/mailer_debug.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const MESSAGE_DATA_COLLECTOR: &str =
    "Symfony\\Component\\Mailer\\DataCollector\\MessageDataCollector";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("mailer.data_collector"), Some(MESSAGE_DATA_COLLECTOR))?
        .args(php_array![service("mailer.message_logger_listener")])?
        .tag(
            "data_collector",
            php_array!["template" => "@WebProfiler/Collector/mailer.html.twig", "id" => "mailer"],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "profiler"],
        )?;

    Ok(())
}
