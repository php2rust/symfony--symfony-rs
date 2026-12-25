//! Port of Symfony\Bundle\WebProfilerBundle\Resources\config\profiler.php:
//! the profiler controllers, the CSP handler, the Twig extensions and the
//! file link formatter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Resources/config/profiler.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, inline_service, param, service, tagged_iterator,
};
use symfony_var_dumper::dumper::abstract_dumper::AbstractDumper;

use crate::services::{
    CODE_EXTENSION, CSP_HANDLER, EXCEPTION_PANEL_CONTROLLER, FILE_LINK_FORMATTER, HTML_DUMPER,
    NONCE_GENERATOR, PROFILER_CONTROLLER, ROUTER_CONTROLLER, WEB_PROFILER_EXTENSION,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("web_profiler.controller.profiler"),
            Some(PROFILER_CONTROLLER),
        )?
        .public()?
        .args(php_array![
            service("router").null_on_invalid(),
            service("profiler").null_on_invalid(),
            service("twig"),
            param("data_collector.templates"),
            service("web_profiler.csp.handler"),
            param("kernel.project_dir"),
        ])?;

    services
        .set(
            Some("web_profiler.controller.router"),
            Some(ROUTER_CONTROLLER),
        )?
        .public()?
        .args(php_array![
            service("profiler").null_on_invalid(),
            service("twig"),
            service("router").null_on_invalid(),
            Value::Null,
            tagged_iterator(
                "routing.expression_language_provider",
                None,
                PhpArray::new(),
                true
            ),
        ])?;

    services
        .set(
            Some("web_profiler.controller.exception_panel"),
            Some(EXCEPTION_PANEL_CONTROLLER),
        )?
        .public()?
        .args(php_array![
            service("error_handler.error_renderer.html"),
            service("profiler").null_on_invalid(),
        ])?;

    services
        .set(Some("web_profiler.csp.handler"), Some(CSP_HANDLER))?
        .args(php_array![inline_service(Some(NONCE_GENERATOR))])?
        .tag("kernel.reset", php_array!["method" => "reset"])?;

    services
        .set(
            Some("twig.extension.webprofiler"),
            Some(WEB_PROFILER_EXTENSION),
        )?
        .args(php_array![
            inline_service(Some(HTML_DUMPER))
                .args(php_array![
                    Value::Null,
                    param("kernel.charset"),
                    AbstractDumper::DUMP_LIGHT_ARRAY,
                ])?
                .call(
                    "setDisplayOptions",
                    php_array![php_array![
                        "maxStringLength" => 4096,
                        "fileLinkFormat" => service("debug.file_link_formatter"),
                    ]],
                    false,
                )?,
        ])?
        .tag("twig.extension", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;

    services
        .set(Some("debug.file_link_formatter"), Some(FILE_LINK_FORMATTER))?
        .args(php_array![
            param("debug.file_link_format"),
            service("request_stack").ignore_on_invalid(),
            param("kernel.project_dir"),
            "/_profiler/open?file=%%f&line=%%l#line%%l",
        ])?;

    services
        .set(Some("debug.file_link_formatter.url_format"), Some("string"))?
        .factory(php_array![FILE_LINK_FORMATTER, "generateUrlFormat"])?
        .args(php_array![
            service("router"),
            "_profiler_open_file",
            "?file=%%f&line=%%l#line%%l",
        ])?;

    services
        .set(Some("twig.extension.code"), Some(CODE_EXTENSION))?
        .args(php_array![
            service("debug.file_link_formatter"),
            param("kernel.project_dir"),
            param("kernel.charset"),
        ])?
        .tag("twig.extension", PhpArray::new())?;
    Ok(())
}
