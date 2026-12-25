//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\routing.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/routing.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, tagged_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .parameters()
        .set("router.request_context.host", "localhost")?
        .set("router.request_context.scheme", "http")?
        .set("router.request_context.base_url", "")?;
    let services = container.services()?;
    services.set(
        Some("routing.resolver"),
        Some("Symfony\\Component\\Config\\Loader\\LoaderResolver"),
    )?;
    services
        .set(
            Some("routing.loader.yml"),
            Some("Symfony\\Component\\Routing\\Loader\\YamlFileLoader"),
        )?
        .args(php_array![service("file_locator"), "%kernel.environment%"])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(
            Some("routing.loader.php"),
            Some("Symfony\\Component\\Routing\\Loader\\PhpFileLoader"),
        )?
        .args(php_array![service("file_locator"), "%kernel.environment%"])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(
            Some("routing.loader.glob"),
            Some("Symfony\\Component\\Routing\\Loader\\GlobFileLoader"),
        )?
        .args(php_array![service("file_locator"), "%kernel.environment%"])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(
            Some("routing.loader.directory"),
            Some("Symfony\\Component\\Routing\\Loader\\DirectoryLoader"),
        )?
        .args(php_array![service("file_locator"), "%kernel.environment%"])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(
            Some("routing.loader.container"),
            Some("Symfony\\Component\\Routing\\Loader\\ContainerLoader"),
        )?
        .args(php_array![
            tagged_locator("routing.route_loader", None, PhpArray::new(), true),
            "%kernel.environment%",
        ])?
        .tag("routing.loader", PhpArray::new())?;
    services
        .set(
            Some("routing.loader.attribute"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Routing\\AttributeRouteControllerLoader"),
        )?
        .args(php_array!["%kernel.environment%"])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(
            Some("routing.loader.attribute.services"),
            Some("Symfony\\Component\\Routing\\Loader\\AttributeServicesLoader"),
        )?
        .args(php_array![abstract_arg(
            "classes tagged with \"routing.controller\""
        ),])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(
            Some("routing.loader.attribute.directory"),
            Some("Symfony\\Component\\Routing\\Loader\\AttributeDirectoryLoader"),
        )?
        .args(php_array![
            service("file_locator"),
            service("routing.loader.attribute"),
        ])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(
            Some("routing.loader.attribute.file"),
            Some("Symfony\\Component\\Routing\\Loader\\AttributeFileLoader"),
        )?
        .args(php_array![
            service("file_locator"),
            service("routing.loader.attribute"),
        ])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(
            Some("routing.loader.psr4"),
            Some("Symfony\\Component\\Routing\\Loader\\Psr4DirectoryLoader"),
        )?
        .args(php_array![service("file_locator")])?
        .tag("routing.loader", php_array!["priority" => -10])?;
    services
        .set(
            Some("routing.loader"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Routing\\DelegatingLoader"),
        )?
        .public()?
        .args(php_array![
            service("routing.resolver"),
            PhpArray::new(), // Default options
            PhpArray::new(), // Default requirements
        ])?;
    services
        .set(Some("router.default"), Some("Symfony\\Bundle\\FrameworkBundle\\Routing\\Router"))?
        .args(php_array![
            service("Psr\\Container\\ContainerInterface"),
            param("router.resource"),
            php_array![
                "cache_dir" => param("router.cache_dir"),
                "debug" => param("kernel.debug"),
                "generator_class" => "Symfony\\Component\\Routing\\Generator\\CompiledUrlGenerator",
                "generator_dumper_class" => "Symfony\\Component\\Routing\\Generator\\Dumper\\CompiledUrlGeneratorDumper",
                "matcher_class" => "Symfony\\Bundle\\FrameworkBundle\\Routing\\RedirectableCompiledUrlMatcher",
                "matcher_dumper_class" => "Symfony\\Component\\Routing\\Matcher\\Dumper\\CompiledUrlMatcherDumper",
            ],
            service("router.request_context").ignore_on_invalid(),
            service("parameter_bag").ignore_on_invalid(),
            service("logger").ignore_on_invalid(),
            param("kernel.default_locale"),
        ])?
        .call("setConfigCacheFactory", php_array![service("config_cache_factory")], false)?
        .tag("monolog.logger", php_array!["channel" => "router"])?
        .tag("container.service_subscriber", php_array!["id" => "routing.loader"])?;
    let _ = services.alias("router", "router.default")?.public();
    services.alias("Symfony\\Component\\Routing\\RouterInterface", "router")?;
    services.alias(
        "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface",
        "router",
    )?;
    services.alias(
        "Symfony\\Component\\Routing\\Matcher\\UrlMatcherInterface",
        "router",
    )?;
    services.alias(
        "Symfony\\Component\\Routing\\RequestContextAwareInterface",
        "router",
    )?;
    services
        .set(
            Some("router.request_context"),
            Some("Symfony\\Component\\Routing\\RequestContext"),
        )?
        .factory(php_array![
            "Symfony\\Component\\Routing\\RequestContext",
            "fromUri",
        ])?
        .args(php_array![
            param("router.request_context.base_url"),
            abstract_arg(
                "Set in FrameworkExtension from the \"router.request_context.host\" parameter"
            ),
            abstract_arg(
                "Set in FrameworkExtension from the \"router.request_context.scheme\" parameter"
            ),
            param("request_listener.http_port"),
            param("request_listener.https_port"),
        ])?
        .call(
            "setParameters",
            php_array![php_array![
                "_functions" => service("router.expression_language_provider").ignore_on_invalid(),
                "_locale" => "%kernel.default_locale%",
            ],],
            false,
        )?
        .configurator(service("router.request_context.resetter"))?;
    services.alias(
        "Symfony\\Component\\Routing\\RequestContext",
        "router.request_context",
    )?;
    services
        .set(
            Some("router.request_context.resetter"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Routing\\RequestContextResetter"),
        )?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("router.expression_language_provider"),
            Some("Symfony\\Component\\Routing\\Matcher\\ExpressionLanguageProvider"),
        )?
        .args(php_array![tagged_locator(
            "routing.expression_language_function",
            Some("function"),
            PhpArray::new(),
            true
        ),])?
        .tag("routing.expression_language_provider", PhpArray::new())?;
    services
        .set(
            Some("router.cache_warmer"),
            Some("Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\RouterCacheWarmer"),
        )?
        .args(php_array![service("Psr\\Container\\ContainerInterface")])?
        .tag("container.service_subscriber", php_array!["id" => "router"])?
        .tag("kernel.cache_warmer", PhpArray::new())?;
    services
        .set(
            Some("router_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\RouterListener"),
        )?
        .args(php_array![
            service("router"),
            service("request_stack"),
            service("router.request_context").ignore_on_invalid(),
            service("logger").ignore_on_invalid(),
            param("kernel.project_dir"),
            param("kernel.debug"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "request"])?;
    services
        .set(
            Some("Symfony\\Bundle\\FrameworkBundle\\Controller\\RedirectController"),
            None,
        )?
        .public()?
        .share(false)?
        .args(php_array![
            service("router"),
            inline_service(Some("int"))
                .factory(php_array![service("router.request_context"), "getHttpPort",])?,
            inline_service(Some("int")).factory(php_array![
                service("router.request_context"),
                "getHttpsPort",
            ])?,
        ])?;
    services
        .set(
            Some("Symfony\\Bundle\\FrameworkBundle\\Controller\\TemplateController"),
            None,
        )?
        .args(php_array![service("twig").ignore_on_invalid()])?
        .public()?;

    Ok(())
}
