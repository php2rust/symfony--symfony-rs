//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\error_renderer.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/error_renderer.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, inline_service, param, service, service_closure,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("error_handler.error_renderer.html"),
            Some("Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer"),
        )?
        .args(php_array![
            inline_service(None)
                .factory(php_array![
                    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer",
                    "isDebug",
                ])?
                .args(php_array![service("request_stack"), param("kernel.debug"),])?,
            param("kernel.charset"),
            service("debug.file_link_formatter").null_on_invalid(),
            param("kernel.project_dir"),
            inline_service(None)
                .factory(php_array![
                    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\HtmlErrorRenderer",
                    "getAndCleanOutputBuffer",
                ])?
                .args(php_array![service("request_stack")])?,
            service("logger").null_on_invalid(),
        ])?;
    services.set(
        Some("error_handler.error_renderer.cli"),
        Some("Symfony\\Component\\ErrorHandler\\ErrorRenderer\\CliErrorRenderer"),
    )?;
    services
        .set(Some("error_handler.error_renderer.default"), Some("Symfony\\Component\\ErrorHandler\\ErrorRenderer\\ErrorRendererInterface"))?
        .factory(php_array![
            "Symfony\\Bundle\\FrameworkBundle\\ErrorHandler\\ErrorRenderer\\RuntimeModeErrorRendererSelector",
            "select",
        ])?
        .args(php_array![
            param("kernel.runtime_mode.web"),
            service_closure("error_renderer.html"),
            service_closure("error_renderer.cli"),
            param("kernel.debug"),
        ])?;
    services.alias("error_renderer.html", "error_handler.error_renderer.html")?;
    services.alias("error_renderer.cli", "error_handler.error_renderer.cli")?;
    services.alias(
        "error_renderer.default",
        "error_handler.error_renderer.default",
    )?;
    services.alias("error_renderer", "error_renderer.default")?;

    Ok(())
}
