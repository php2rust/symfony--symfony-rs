//! The service definitions of `Resources/config/debug_prod.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/debug_prod.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, param, service};

const DEBUG_HANDLERS_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\DebugHandlersListener";
const ERROR_HANDLER_CONFIGURATOR: &str =
    "Symfony\\Component\\HttpKernel\\Debug\\ErrorHandlerConfigurator";
const FILE_LINK_FORMATTER: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\FileLinkFormatter";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container
        .parameters()
        .set("debug.error_handler.throw_at", -1)?;
    services
        .set(
            Some("debug.error_handler_configurator"),
            Some(ERROR_HANDLER_CONFIGURATOR),
        )?
        .public()?
        .args(php_array![
            service("logger").null_on_invalid(),
            Value::Null,
            param("debug.error_handler.throw_at"),
            param("kernel.debug"),
            param("kernel.debug"),
            Value::Null
        ])?
        .tag("monolog.logger", php_array!["channel" => "php"])?;
    services
        .set(
            Some("debug.debug_handlers_listener"),
            Some(DEBUG_HANDLERS_LISTENER),
        )?
        .args(php_array![Value::Null, param("kernel.runtime_mode.web")])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(Some("debug.file_link_formatter"), Some(FILE_LINK_FORMATTER))?
        .args(php_array![param("debug.file_link_format")])?;
    services.alias(FILE_LINK_FORMATTER, "debug.file_link_formatter")?;

    Ok(())
}
