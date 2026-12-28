//! The service definitions of `Resources/config/services.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/services.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, tagged_iterator,
};
use symfony_dependency_injection::{Parameter, Result};

const ASCII_SLUGGER: &str = "Symfony\\Component\\String\\Slugger\\AsciiSlugger";
const CACHE_WARMER_AGGREGATE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerAggregate";
const CHAIN_CACHE_CLEARER: &str = "Symfony\\Component\\HttpKernel\\CacheClearer\\ChainCacheClearer";
const EXPRESSION_COLLECTOR: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\ExpressionCollector";
const EXPRESSION_LANGUAGE_CACHE_WARMER: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\ExpressionLanguageCacheWarmer";
const FILE_LOCATOR: &str = "Symfony\\Component\\HttpKernel\\Config\\FileLocator";
const HTTP_CACHE: &str = "Symfony\\Bundle\\FrameworkBundle\\HttpCache\\HttpCache";
const HTTP_KERNEL: &str = "Symfony\\Component\\HttpKernel\\HttpKernel";
const HTTP_KERNEL_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\HttpKernelInterface";
const HTTP_KERNEL_RUNNER: &str = "Symfony\\Component\\Runtime\\Runner\\Symfony\\HttpKernelRunner";
const KERNEL_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\KernelInterface";
const LAZY_STRING: &str = "Symfony\\Component\\String\\LazyString";
const LOCALE_AWARE_LISTENER: &str =
    "Symfony\\Component\\HttpKernel\\EventListener\\LocaleAwareListener";
const REQUEST: &str = "Symfony\\Component\\HttpFoundation\\Request";
const REQUEST_STACK: &str = "Symfony\\Component\\HttpFoundation\\RequestStack";
const RESPONSE: &str = "Symfony\\Component\\HttpFoundation\\Response";
const RESPONSE_RUNNER: &str = "Symfony\\Component\\Runtime\\Runner\\Symfony\\ResponseRunner";
const SERVICES_RESETTER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\DependencyInjection\\ServicesResetterInterface";
const SESSION_INTERFACE: &str = "Symfony\\Component\\HttpFoundation\\Session\\SessionInterface";
const SLUGGER_INTERFACE: &str = "Symfony\\Component\\String\\Slugger\\SluggerInterface";
const STORE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\Store";
const STORE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\HttpCache\\StoreInterface";
const SYMFONY_RUNTIME: &str = "Symfony\\Component\\Runtime\\SymfonyRuntime";
const URI_SIGNER: &str = "Symfony\\Component\\HttpFoundation\\UriSigner";
const URL_HELPER: &str = "Symfony\\Component\\HttpFoundation\\UrlHelper";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(Some("http_kernel"), Some(HTTP_KERNEL))?
        .public()?
        .args(php_array![
            service("event_dispatcher"),
            service("controller_resolver"),
            service("request_stack"),
            service("argument_resolver"),
            false
        ])?
        .tag("container.hot_path", PhpArray::new())?
        .tag(
            "container.preload",
            php_array!["class" => HTTP_KERNEL_RUNNER],
        )?
        .tag("container.preload", php_array!["class" => RESPONSE_RUNNER])?
        .tag("container.preload", php_array!["class" => SYMFONY_RUNTIME])?;
    services.alias(HTTP_KERNEL_INTERFACE, "http_kernel")?;
    services
        .set(Some("request_stack"), Some(REQUEST_STACK))?
        .tag(
            "kernel.reset",
            php_array!["method" => "resetRequestFormats", "on_invalid" => "ignore"],
        )?
        .public()?;
    services.alias(REQUEST_STACK, "request_stack")?;
    services
        .set(Some("http_cache"), Some(HTTP_CACHE))?
        .args(php_array![
            service("kernel"),
            service("http_cache.store"),
            service("esi").null_on_invalid(),
            abstract_arg("options")
        ])?
        .tag("container.hot_path", PhpArray::new())?;
    services
        .set(Some("http_cache.store"), Some(STORE))?
        .args(php_array!["%kernel.share_dir%/http_cache"])?
        .tag("kernel.test_state", php_array!["method" => "clear"])?;
    services.alias(STORE_INTERFACE, "http_cache.store")?;
    services
        .set(Some("url_helper"), Some(URL_HELPER))?
        .args(php_array![
            service("request_stack"),
            service("router").ignore_on_invalid()
        ])?;
    services.alias(URL_HELPER, "url_helper")?;
    services
        .set(Some("cache_warmer"), Some(CACHE_WARMER_AGGREGATE))?
        .public()?
        .args(php_array![
            tagged_iterator("kernel.cache_warmer", None, PhpArray::new(), true),
            param("kernel.debug"),
            "%kernel.build_dir%/%kernel.container_class%Deprecations.log"
        ])?
        .tag("container.no_preload", PhpArray::new())?;
    services
        .set(
            Some("expression_language.collector"),
            Some(EXPRESSION_COLLECTOR),
        )?
        .args(php_array![
            abstract_arg("controller classes, set in RegisterCompiledExpressionLanguagesPass"),
            abstract_arg(concat!(
                "controller attributes holding expressions, set in ",
                "RegisterCompiledExpressionLanguagesPass"
            )),
            abstract_arg("more expressions, set in RegisterCompiledExpressionLanguagesPass")
        ])?;
    services
        .set(
            Some("expression_language.cache_warmer"),
            Some(EXPRESSION_LANGUAGE_CACHE_WARMER),
        )?
        .args(php_array![
            abstract_arg("expression languages, set in RegisterCompiledExpressionLanguagesPass"),
            abstract_arg(concat!(
                "files to compile the expressions into, set in ",
                "RegisterCompiledExpressionLanguagesPass"
            )),
            service("expression_language.collector")
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?;
    services
        .set(Some("cache_clearer"), Some(CHAIN_CACHE_CLEARER))?
        .args(php_array![tagged_iterator(
            "kernel.cache_clearer",
            None,
            PhpArray::new(),
            true
        )])?;
    services.alias(KERNEL_INTERFACE, "kernel")?;
    services.alias(FILE_LOCATOR, "file_locator")?.deprecate(
        "symfony/framework-bundle",
        "8.1",
        concat!(
            "The \"%alias_id%\" alias is deprecated, use ",
            "\"Symfony\\Component\\DependencyInjection\\Kernel\\FileLocator\" ",
            "instead."
        ),
    )?;
    services
        .set(Some("uri_signer"), Some(URI_SIGNER))?
        .args(php_array![
            Parameter::new("kernel.secret"),
            "_hash",
            "_expiration",
            service("clock").null_on_invalid()
        ])?
        .lazy(true)?;
    services.alias(URI_SIGNER, "uri_signer")?;
    services
        .alias(SERVICES_RESETTER_INTERFACE, "services_resetter")?
        .deprecate(
            "symfony/framework-bundle",
            "8.1",
            concat!(
                "The \"%alias_id%\" alias is deprecated, use ",
                "\"Symfony\\Component\\DependencyInjection\\ServicesResetterInterface\"",
                " instead."
            ),
        )?;
    services
        .set(Some("locale_aware_listener"), Some(LOCALE_AWARE_LISTENER))?
        .args(php_array![PhpArray::new(), service("request_stack")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some("slugger"), Some(ASCII_SLUGGER))?
        .args(php_array![param("kernel.default_locale")])?
        .tag("kernel.locale_aware", PhpArray::new())?;
    services.alias(SLUGGER_INTERFACE, "slugger")?;
    services
        .set(Some("container.getenv"), Some("Closure"))?
        .factory(php_array!["Closure", "fromCallable"])?
        .args(php_array![php_array![
            service("service_container"),
            "getEnv"
        ]])?
        .tag(
            "routing.expression_language_function",
            php_array!["function" => "env"],
        )?;
    services
        .set(Some("container.env"), Some(LAZY_STRING))?
        .r#abstract(true)?
        .factory(php_array![LAZY_STRING, "fromCallable"])?
        .args(php_array![service("container.getenv")])?;
    services
        .set(Some(REQUEST), None)?
        .r#abstract(true)?
        .tag("container.excluded", PhpArray::new())?;
    services
        .set(Some(RESPONSE), None)?
        .r#abstract(true)?
        .tag("container.excluded", PhpArray::new())?;
    services
        .set(Some(SESSION_INTERFACE), None)?
        .r#abstract(true)?
        .tag("container.excluded", PhpArray::new())?;

    Ok(())
}
