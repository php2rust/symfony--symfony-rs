//! The service definitions of `Resources/config/routing.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Resources/config/routing.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, tagged_locator,
};

const ATTRIBUTE_DIRECTORY_LOADER: &str =
    "Symfony\\Component\\Routing\\Loader\\AttributeDirectoryLoader";
const ATTRIBUTE_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\AttributeFileLoader";
const ATTRIBUTE_ROUTE_CONTROLLER_LOADER: &str =
    "Symfony\\Component\\Routing\\Loader\\AttributeRouteControllerLoader";
const ATTRIBUTE_SERVICES_LOADER: &str =
    "Symfony\\Component\\Routing\\Loader\\AttributeServicesLoader";
const COMPILED_URL_GENERATOR: &str = "Symfony\\Component\\Routing\\Generator\\CompiledUrlGenerator";
const COMPILED_URL_GENERATOR_DUMPER: &str =
    "Symfony\\Component\\Routing\\Generator\\Dumper\\CompiledUrlGeneratorDumper";
const COMPILED_URL_MATCHER_DUMPER: &str =
    "Symfony\\Component\\Routing\\Matcher\\Dumper\\CompiledUrlMatcherDumper";
const CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";
const CONTAINER_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\ContainerLoader";
const DELEGATING_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\DelegatingLoader";
const DIRECTORY_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\DirectoryLoader";
const EXPRESSION_LANGUAGE_PROVIDER: &str =
    "Symfony\\Component\\Routing\\Matcher\\ExpressionLanguageProvider";
const GLOB_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\GlobFileLoader";
const LOADER_RESOLVER: &str = "Symfony\\Component\\Config\\Loader\\LoaderResolver";
const PHP_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\PhpFileLoader";
const PSR4_DIRECTORY_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\Psr4DirectoryLoader";
const REDIRECTABLE_COMPILED_URL_MATCHER: &str =
    "Symfony\\Component\\Routing\\Matcher\\RedirectableCompiledUrlMatcher";
const REDIRECT_CONTROLLER: &str = "Symfony\\Component\\Routing\\Controller\\RedirectController";
const REQUEST_CONTEXT: &str = "Symfony\\Component\\Routing\\RequestContext";
const REQUEST_CONTEXT_AWARE_INTERFACE: &str =
    "Symfony\\Component\\Routing\\RequestContextAwareInterface";
const REQUEST_CONTEXT_RESETTER: &str =
    "Symfony\\Component\\Routing\\DependencyInjection\\RequestContextResetter";
const ROUTER: &str = "Symfony\\Component\\Routing\\DependencyInjection\\Router";
const ROUTER_CACHE_WARMER: &str = "Symfony\\Component\\Routing\\CacheWarmer\\RouterCacheWarmer";
const ROUTER_INTERFACE: &str = "Symfony\\Component\\Routing\\RouterInterface";
const ROUTER_LISTENER: &str = "Symfony\\Component\\HttpKernel\\EventListener\\RouterListener";
const URL_GENERATOR_INTERFACE: &str =
    "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface";
const URL_MATCHER_INTERFACE: &str = "Symfony\\Component\\Routing\\Matcher\\UrlMatcherInterface";
const YAML_FILE_LOADER: &str = "Symfony\\Component\\Routing\\Loader\\YamlFileLoader";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container
        .parameters()
        .set("router.request_context.host", "localhost")?
        .set("router.request_context.scheme", "http")?
        .set("router.request_context.base_url", "")?;
    services.set(Some("routing.resolver"), Some(LOADER_RESOLVER))?;
    services
        .set(Some("routing.loader.yml"), Some(YAML_FILE_LOADER))?
        .args(php_array![service("file_locator"), "%kernel.environment%"])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(Some("routing.loader.php"), Some(PHP_FILE_LOADER))?
        .args(php_array![service("file_locator"), "%kernel.environment%"])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(Some("routing.loader.glob"), Some(GLOB_FILE_LOADER))?
        .args(php_array![service("file_locator"), "%kernel.environment%"])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(Some("routing.loader.directory"), Some(DIRECTORY_LOADER))?
        .args(php_array![service("file_locator"), "%kernel.environment%"])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(Some("routing.loader.container"), Some(CONTAINER_LOADER))?
        .args(php_array![
            tagged_locator("routing.route_loader", None, PhpArray::new(), true),
            "%kernel.environment%"
        ])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(
            Some("routing.loader.attribute"),
            Some(ATTRIBUTE_ROUTE_CONTROLLER_LOADER),
        )?
        .args(php_array!["%kernel.environment%"])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(
            Some("routing.loader.attribute.services"),
            Some(ATTRIBUTE_SERVICES_LOADER),
        )?
        .args(php_array![abstract_arg(
            "classes tagged with \"routing.controller\""
        )])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(
            Some("routing.loader.attribute.directory"),
            Some(ATTRIBUTE_DIRECTORY_LOADER),
        )?
        .args(php_array![
            service("file_locator"),
            service("routing.loader.attribute")
        ])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(
            Some("routing.loader.attribute.file"),
            Some(ATTRIBUTE_FILE_LOADER),
        )?
        .args(php_array![
            service("file_locator"),
            service("routing.loader.attribute")
        ])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(Some("routing.loader.psr4"), Some(PSR4_DIRECTORY_LOADER))?
        .args(php_array![service("file_locator")])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(Some("routing.loader"), Some(DELEGATING_LOADER))?
        .public()?
        .args(php_array![
            service("routing.resolver"),
            PhpArray::new(),
            PhpArray::new(),
            PhpArray::new()
        ])?;
    services.set(Some("router.default"), Some(ROUTER))?.args(php_array![service(CONTAINER_INTERFACE), param("router.resource"), php_array!["cache_dir" => param("router.cache_dir"), "debug" => param("kernel.debug"), "generator_class" => COMPILED_URL_GENERATOR, "generator_dumper_class" => COMPILED_URL_GENERATOR_DUMPER, "matcher_class" => REDIRECTABLE_COMPILED_URL_MATCHER, "matcher_dumper_class" => COMPILED_URL_MATCHER_DUMPER], service("router.request_context").ignore_on_invalid(), service("parameter_bag").ignore_on_invalid(), service("logger").ignore_on_invalid(), param("kernel.default_locale")])?.call("setConfigCacheFactory", php_array![service("config_cache_factory")], false)?.tag("monolog.logger", php_array!["channel" => "router"])?.tag("container.service_subscriber", php_array!["id" => "routing.loader"])?;
    let _ = services.alias("router", "router.default")?.public();
    services.alias(ROUTER_INTERFACE, "router")?;
    services.alias(URL_GENERATOR_INTERFACE, "router")?;
    services.alias(URL_MATCHER_INTERFACE, "router")?;
    services.alias(REQUEST_CONTEXT_AWARE_INTERFACE, "router")?;
    services.set(Some("router.request_context"), Some(REQUEST_CONTEXT))?.factory(php_array![REQUEST_CONTEXT, "fromUri"])?.args(php_array![param("router.request_context.base_url"), abstract_arg(concat!("Set in FrameworkExtension from the ", "\"router.request_context.host\" parameter")), abstract_arg(concat!("Set in FrameworkExtension from the ", "\"router.request_context.scheme\" parameter")), param("request_listener.http_port"), param("request_listener.https_port")])?.call("setParameters", php_array![php_array!["_functions" => service("router.expression_language_provider").ignore_on_invalid(), "_locale" => "%kernel.default_locale%"]], false)?.configurator(service("router.request_context.resetter"))?;
    services.alias(REQUEST_CONTEXT, "router.request_context")?;
    services
        .set(
            Some("router.request_context.resetter"),
            Some(REQUEST_CONTEXT_RESETTER),
        )?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("router.expression_language_provider"),
            Some(EXPRESSION_LANGUAGE_PROVIDER),
        )?
        .args(php_array![tagged_locator(
            "routing.expression_language_function",
            Some("function"),
            PhpArray::new(),
            true
        )])?
        .tag("routing.expression_language_provider", PhpArray::new())?;
    services
        .set(Some("router.cache_warmer"), Some(ROUTER_CACHE_WARMER))?
        .args(php_array![service(CONTAINER_INTERFACE)])?
        .tag("container.service_subscriber", php_array!["id" => "router"])?
        .tag("kernel.cache_warmer", PhpArray::new())?;
    services
        .set(Some("router_listener"), Some(ROUTER_LISTENER))?
        .args(php_array![
            service("router"),
            service("request_stack"),
            service("router.request_context").ignore_on_invalid(),
            service("logger").ignore_on_invalid(),
            param("kernel.project_dir"),
            param("kernel.debug")
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "request"])?;
    services
        .alias(
            "Symfony\\Bundle\\FrameworkBundle\\Controller\\RedirectController",
            REDIRECT_CONTROLLER,
        )?
        .public()
        .deprecate(
            "symfony/routing",
            "8.2",
            concat!(
                "The \"%alias_id%\" service is deprecated, use the ",
                "\"redirect_to_route\" or \"redirect_to\" routing option instead."
            ),
        )?;
    services
        .set(Some(REDIRECT_CONTROLLER), None)?
        .public()?
        .share(false)?
        .args(php_array![
            service("router"),
            inline_service(Some("int"))
                .factory(php_array![service("router.request_context"), "getHttpPort"])?,
            inline_service(Some("int")).factory(php_array![
                service("router.request_context"),
                "getHttpsPort"
            ])?
        ])?;
    services
        .set(
            Some("container.get_routing_condition_service"),
            Some("Closure"),
        )?
        .public()?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![
            tagged_locator(
                "routing.condition_service",
                Some("alias"),
                PhpArray::new(),
                true
            ),
            "get"
        ]])?
        .tag(
            "routing.expression_language_function",
            php_array!["function" => "service"],
        )?;

    Ok(())
}
