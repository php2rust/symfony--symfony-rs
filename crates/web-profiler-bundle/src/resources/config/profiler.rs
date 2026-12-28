//! The service definitions of `Resources/config/profiler.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-profiler-bundle Resources/config/profiler.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, inline_service, param, service, tagged_iterator,
};

const CODE_EXTENSION: &str = "Symfony\\Bundle\\WebProfilerBundle\\Profiler\\CodeExtension";
const CONTENT_SECURITY_POLICY_HANDLER: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\Csp\\ContentSecurityPolicyHandler";
const EXCEPTION_PANEL_CONTROLLER: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\Controller\\ExceptionPanelController";
const FILE_LINK_FORMATTER: &str =
    "Symfony\\Component\\ErrorHandler\\ErrorRenderer\\FileLinkFormatter";
const HTML_DUMPER: &str = "Symfony\\Component\\VarDumper\\Dumper\\HtmlDumper";
const NONCE_GENERATOR: &str = "Symfony\\Bundle\\WebProfilerBundle\\Csp\\NonceGenerator";
const PROFILER_CONTROLLER: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\Controller\\ProfilerController";
const PROFILER_LINK_LOG_LISTENER: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\EventListener\\ProfilerLinkLogListener";
const ROUTER_CONTROLLER: &str = "Symfony\\Bundle\\WebProfilerBundle\\Controller\\RouterController";
const WEB_PROFILER_EXTENSION: &str =
    "Symfony\\Bundle\\WebProfilerBundle\\Twig\\WebProfilerExtension";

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
            param("kernel.project_dir")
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
            )
        ])?;
    services
        .set(
            Some("web_profiler.controller.exception_panel"),
            Some(EXCEPTION_PANEL_CONTROLLER),
        )?
        .public()?
        .args(php_array![
            service("error_handler.error_renderer.html"),
            service("profiler").null_on_invalid()
        ])?;
    services
        .set(
            Some("web_profiler.csp.handler"),
            Some(CONTENT_SECURITY_POLICY_HANDLER),
        )?
        .args(php_array![inline_service(Some(NONCE_GENERATOR))])?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services.set(Some("twig.extension.webprofiler"), Some(WEB_PROFILER_EXTENSION))?.args(php_array![inline_service(Some(HTML_DUMPER)).args(php_array![Value::Null, param("kernel.charset"), 1i64 /* HtmlDumper::DUMP_LIGHT_ARRAY */])?.call("setDisplayOptions", php_array![php_array!["maxStringLength" => 4096, "fileLinkFormat" => service("debug.file_link_formatter")]], false)?])?.tag("twig.extension", PhpArray::new())?.tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(Some("debug.file_link_formatter"), Some(FILE_LINK_FORMATTER))?
        .args(php_array![
            param("debug.file_link_format"),
            service("request_stack").ignore_on_invalid(),
            param("kernel.project_dir"),
            "/_profiler/open?file=%%f&line=%%l#line%%l"
        ])?;
    services
        .set(Some("debug.file_link_formatter.url_format"), Some("string"))?
        .factory(php_array![FILE_LINK_FORMATTER, "generateUrlFormat"])?
        .args(php_array![
            service("router"),
            "_profiler_open_file",
            "?file=%%f&line=%%l#line%%l"
        ])?;
    services
        .set(Some("twig.extension.code"), Some(CODE_EXTENSION))?
        .args(php_array![
            service("debug.file_link_formatter"),
            param("kernel.project_dir"),
            param("kernel.charset")
        ])?
        .tag("twig.extension", PhpArray::new())?;
    services
        .set(
            Some("web_profiler.profiler_link_log_listener"),
            Some(PROFILER_LINK_LOG_LISTENER),
        )?
        .args(php_array![
            service("logger").null_on_invalid(),
            service("router").ignore_on_invalid()
        ])?
        .tag("monolog.logger", php_array!["channel" => "profiler"])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
