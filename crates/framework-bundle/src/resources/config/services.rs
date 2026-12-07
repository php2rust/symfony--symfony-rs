//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\services.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/services.php

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_iterator, tagged_locator,
};
use symfony_dependency_injection::reference::Parameter;

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("http_kernel"),
            Some("Symfony\\Component\\HttpKernel\\HttpKernel"),
        )?
        .public()?
        .args(php_array![
            service("event_dispatcher"),
            service("controller_resolver"),
            service("request_stack"),
            service("argument_resolver"),
            false,
        ])?
        .tag("container.hot_path", PhpArray::new())?
        .tag(
            "container.preload",
            php_array![
                "class" => "Symfony\\Component\\Runtime\\Runner\\Symfony\\HttpKernelRunner",
            ],
        )?
        .tag(
            "container.preload",
            php_array![
                "class" => "Symfony\\Component\\Runtime\\Runner\\Symfony\\ResponseRunner",
            ],
        )?
        .tag(
            "container.preload",
            php_array![
                "class" => "Symfony\\Component\\Runtime\\SymfonyRuntime",
            ],
        )?;
    services.alias(
        "Symfony\\Component\\HttpKernel\\HttpKernelInterface",
        "http_kernel",
    )?;
    services
        .set(
            Some("request_stack"),
            Some("Symfony\\Component\\HttpFoundation\\RequestStack"),
        )?
        .tag(
            "kernel.reset",
            php_array![
                "method" => "resetRequestFormats",
                "on_invalid" => "ignore",
            ],
        )?
        .public()?;
    services.alias(
        "Symfony\\Component\\HttpFoundation\\RequestStack",
        "request_stack",
    )?;
    services
        .set(
            Some("http_cache"),
            Some("Symfony\\Bundle\\FrameworkBundle\\HttpCache\\HttpCache"),
        )?
        .args(php_array![
            service("kernel"),
            service("http_cache.store"),
            service("esi").null_on_invalid(),
            abstract_arg("options"),
        ])?
        .tag("container.hot_path", PhpArray::new())?;
    services
        .set(
            Some("http_cache.store"),
            Some("Symfony\\Component\\HttpKernel\\HttpCache\\Store"),
        )?
        .args(php_array!["%kernel.share_dir%/http_cache"])?;
    services.alias(
        "Symfony\\Component\\HttpKernel\\HttpCache\\StoreInterface",
        "http_cache.store",
    )?;
    services
        .set(
            Some("url_helper"),
            Some("Symfony\\Component\\HttpFoundation\\UrlHelper"),
        )?
        .args(php_array![
            service("request_stack"),
            service("router").ignore_on_invalid(),
        ])?;
    services.alias(
        "Symfony\\Component\\HttpFoundation\\UrlHelper",
        "url_helper",
    )?;
    services
        .set(
            Some("cache_warmer"),
            Some("Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerAggregate"),
        )?
        .public()?
        .args(php_array![
            tagged_iterator("kernel.cache_warmer", None, PhpArray::new(), true),
            param("kernel.debug"),
            "%kernel.build_dir%/%kernel.container_class%Deprecations.log",
        ])?
        .tag("container.no_preload", PhpArray::new())?;
    services
        .set(
            Some("cache_clearer"),
            Some("Symfony\\Component\\HttpKernel\\CacheClearer\\ChainCacheClearer"),
        )?
        .args(php_array![tagged_iterator(
            "kernel.cache_clearer",
            None,
            PhpArray::new(),
            true
        ),])?;
    services.alias("Symfony\\Component\\HttpKernel\\KernelInterface", "kernel")?;
    services
        .alias("Symfony\\Component\\HttpKernel\\Config\\FileLocator", "file_locator")?
        .deprecate("symfony/framework-bundle", "8.1", "The \"%alias_id%\" alias is deprecated, use \"Symfony\\Component\\DependencyInjection\\Kernel\\FileLocator\" instead.")?;
    services
        .set(
            Some("uri_signer"),
            Some("Symfony\\Component\\HttpFoundation\\UriSigner"),
        )?
        .args(php_array![
            Value::from(Parameter::new("kernel.secret")),
            "_hash",
            "_expiration",
            service("clock").null_on_invalid(),
        ])?
        .lazy(true)?;
    services.alias(
        "Symfony\\Component\\HttpFoundation\\UriSigner",
        "uri_signer",
    )?;
    services
        .alias("Symfony\\Component\\HttpKernel\\DependencyInjection\\ServicesResetterInterface", "services_resetter")?
        .deprecate("symfony/framework-bundle", "8.1", "The \"%alias_id%\" alias is deprecated, use \"Symfony\\Component\\DependencyInjection\\ServicesResetterInterface\" instead.")?;
    services
        .set(
            Some("locale_aware_listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\LocaleAwareListener"),
        )?
        .args(php_array![
            PhpArray::new(), // locale aware services
            service("request_stack"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(
            Some("slugger"),
            Some("Symfony\\Component\\String\\Slugger\\AsciiSlugger"),
        )?
        .args(php_array![param("kernel.default_locale")])?
        .tag("kernel.locale_aware", PhpArray::new())?;
    services.alias(
        "Symfony\\Component\\String\\Slugger\\SluggerInterface",
        "slugger",
    )?;
    services
        .set(Some("container.getenv"), Some("Closure"))?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![
            service("service_container"),
            "getEnv"
        ],])?
        .tag(
            "routing.expression_language_function",
            php_array!["function" => "env"],
        )?;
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
            "get",
        ],])?
        .tag(
            "routing.expression_language_function",
            php_array!["function" => "service"],
        )?;
    // inherit from this service to lazily access env vars
    services
        .set(
            Some("container.env"),
            Some("Symfony\\Component\\String\\LazyString"),
        )?
        .r#abstract(true)?
        .factory(php_array![
            "Symfony\\Component\\String\\LazyString",
            "fromCallable",
        ])?
        .args(php_array![service("container.getenv")])?;
    // register as abstract and excluded, aka not-autowirable types
    services
        .set(Some("Symfony\\Component\\HttpFoundation\\Request"), None)?
        .r#abstract(true)?
        .tag("container.excluded", PhpArray::new())?;
    services
        .set(Some("Symfony\\Component\\HttpFoundation\\Response"), None)?
        .r#abstract(true)?
        .tag("container.excluded", PhpArray::new())?;
    services
        .set(
            Some("Symfony\\Component\\HttpFoundation\\Session\\SessionInterface"),
            None,
        )?
        .r#abstract(true)?
        .tag("container.excluded", PhpArray::new())?;

    Ok(())
}
