//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\debug_prod.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/debug_prod.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, param, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .parameters()
        .set("debug.error_handler.throw_at", -1)?;
    let services = container.services()?;
    services
        .set(
            Some("debug.error_handler_configurator"),
            Some("Symfony\\Component\\HttpKernel\\Debug\\ErrorHandlerConfigurator"),
        )?
        .public()?
        .args(php_array![
            service("logger").null_on_invalid(),
            Value::Null, // Log levels map for enabled error levels
            param("debug.error_handler.throw_at"),
            param("kernel.debug"),
            param("kernel.debug"),
            Value::Null, // Deprecation logger if different from the one above
        ])?
        .tag("monolog.logger", php_array!["channel" => "php"])?;
    services
        .set(
            Some("debug.debug_handlers_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\DebugHandlersListener"),
        )?
        .args(php_array![Value::Null, param("kernel.runtime_mode.web")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("debug.file_link_formatter"),
            Some("Symfony\\Component\\ErrorHandler\\ErrorRenderer\\FileLinkFormatter"),
        )?
        .args(php_array![param("debug.file_link_format")])?;
    services.alias(
        "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\FileLinkFormatter",
        "debug.file_link_formatter",
    )?;

    Ok(())
}
