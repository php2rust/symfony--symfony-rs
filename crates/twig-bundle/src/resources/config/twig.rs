//! Port of Symfony\Bundle\TwigBundle\Resources\config\twig.php: the service
//! definitions `TwigExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Resources/config/twig.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, tagged_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const ENVIRONMENT: &str = "Twig\\Environment";
const FILESYSTEM_CACHE: &str = "Twig\\Cache\\FilesystemCache";
const TWIG_ERROR_RENDERER: &str = "Symfony\\Bridge\\Twig\\ErrorRenderer\\TwigErrorRenderer";

/// The classes `twig` is tagged to preload.
const PRELOADED: &[&str] = &[
    FILESYSTEM_CACHE,
    "Twig\\Extension\\CoreExtension",
    "Twig\\Extension\\EscaperExtension",
    "Twig\\Extension\\OptimizerExtension",
    "Twig\\Extension\\StagingExtension",
    "Twig\\ExpressionParser\\Infix\\BinaryOperatorExpressionParser",
    "Twig\\ExtensionSet",
    "Twig\\Template",
    "Twig\\TemplateWrapper",
];

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(
    clippy::too_many_lines,
    reason = "one upstream file, kept in its order"
)]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    let mut twig = services
        .set(Some("twig"), Some(ENVIRONMENT))?
        .args(php_array![
            service("twig.loader"),
            abstract_arg("Twig options")
        ])?
        .call(
            "addGlobal",
            php_array!["app", service("twig.app_variable")],
            false,
        )?
        .call(
            "addRuntimeLoader",
            php_array![service("twig.runtime_loader")],
            false,
        )?
        .configurator(php_array![
            service("twig.configurator.environment"),
            "configure"
        ])?;
    for class in PRELOADED {
        twig = twig.tag("container.preload", php_array!["class" => *class])?;
    }
    twig.tag("kernel.reset", php_array!["method" => "?resetGlobals"])?;
    services.alias(ENVIRONMENT, "twig")?;

    services
        .set(
            Some("twig.app_variable"),
            Some("Symfony\\Bridge\\Twig\\AppVariable"),
        )?
        .call(
            "setEnvironment",
            php_array![param("kernel.environment")],
            false,
        )?
        .call("setDebug", php_array![param("kernel.debug")], false)?
        .call(
            "setTokenStorage",
            php_array![service("security.token_storage").ignore_on_invalid()],
            false,
        )?
        .call(
            "setRequestStack",
            php_array![service("request_stack").ignore_on_invalid()],
            false,
        )?
        .call(
            "setLocaleSwitcher",
            php_array![service("translation.locale_switcher").ignore_on_invalid()],
            false,
        )?
        .call(
            "setEnabledLocales",
            php_array![param("kernel.enabled_locales")],
            false,
        )?;

    services
        .set(
            Some("twig.template_iterator"),
            Some("Symfony\\Bundle\\TwigBundle\\TemplateIterator"),
        )?
        .args(php_array![
            service("kernel"),
            abstract_arg("Twig paths"),
            param("twig.default_path"),
            abstract_arg("File name pattern"),
        ])?;

    services
        .set(
            Some("twig.template_cache.runtime_cache"),
            Some(FILESYSTEM_CACHE),
        )?
        .args(php_array!["%kernel.cache_dir%/twig"])?;

    services
        .set(
            Some("twig.template_cache.readonly_cache"),
            Some("Twig\\Cache\\ReadOnlyFilesystemCache"),
        )?
        .args(php_array!["%kernel.build_dir%/twig"])?;

    services
        .set(
            Some("twig.template_cache.warmup_cache"),
            Some(FILESYSTEM_CACHE),
        )?
        .args(php_array!["%kernel.build_dir%/twig"])?;

    services
        .set(
            Some("twig.template_cache.chain"),
            Some("Twig\\Cache\\ChainCache"),
        )?
        .args(php_array![php_array![
            service("twig.template_cache.readonly_cache"),
            service("twig.template_cache.runtime_cache"),
        ]])?;

    services
        .set(
            Some("twig.template_cache_warmer"),
            Some("Symfony\\Bundle\\TwigBundle\\CacheWarmer\\TemplateCacheWarmer"),
        )?
        .args(php_array![
            service("Psr\\Container\\ContainerInterface"),
            service("twig.template_iterator"),
            service("twig.template_cache.warmup_cache"),
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?
        .tag("container.service_subscriber", php_array!["id" => "twig"])?;

    services
        .set(
            Some("twig.loader.native_filesystem"),
            Some("Twig\\Loader\\FilesystemLoader"),
        )?
        .args(php_array![PhpArray::new(), param("kernel.project_dir")])?
        .tag("twig.loader", PhpArray::new())?;

    services.set(Some("twig.loader.chain"), Some("Twig\\Loader\\ChainLoader"))?;

    services
        .set(
            Some("twig.extension.profiler"),
            Some("Symfony\\Bridge\\Twig\\Extension\\ProfilerExtension"),
        )?
        .args(php_array![
            service("twig.profile"),
            service("debug.stopwatch").ignore_on_invalid(),
        ])?;

    services.set(Some("twig.profile"), Some("Twig\\Profiler\\Profile"))?;

    services
        .set(
            Some("data_collector.twig"),
            Some("Symfony\\Bridge\\Twig\\DataCollector\\TwigDataCollector"),
        )?
        .args(php_array![service("twig.profile"), service("twig")])?
        .tag(
            "data_collector",
            php_array![
                "template" => "@WebProfiler/Collector/twig.html.twig",
                "id" => "twig",
                "priority" => 257,
            ],
        )?;

    services
        .set(
            Some("twig.extension.trans"),
            Some("Symfony\\Bridge\\Twig\\Extension\\TranslationExtension"),
        )?
        .args(php_array![service("translator").null_on_invalid()])?
        .tag("twig.extension", PhpArray::new())?;

    services
        .set(
            Some("twig.extension.assets"),
            Some("Symfony\\Bridge\\Twig\\Extension\\AssetExtension"),
        )?
        .args(php_array![service("assets.packages")])?;

    services
        .set(
            Some("twig.extension.routing"),
            Some("Symfony\\Bridge\\Twig\\Extension\\RoutingExtension"),
        )?
        .args(php_array![service("router")])?;

    services.set(
        Some("twig.extension.yaml"),
        Some("Symfony\\Bridge\\Twig\\Extension\\YamlExtension"),
    )?;

    services
        .set(
            Some("twig.extension.debug.stopwatch"),
            Some("Symfony\\Bridge\\Twig\\Extension\\StopwatchExtension"),
        )?
        .args(php_array![
            service("debug.stopwatch").ignore_on_invalid(),
            param("kernel.debug"),
        ])?;

    services.set(
        Some("twig.extension.expression"),
        Some("Symfony\\Bridge\\Twig\\Extension\\ExpressionExtension"),
    )?;

    services.set(
        Some("twig.extension.emoji"),
        Some("Symfony\\Bridge\\Twig\\Extension\\EmojiExtension"),
    )?;

    services
        .set(
            Some("twig.extension.htmlsanitizer"),
            Some("Symfony\\Bridge\\Twig\\Extension\\HtmlSanitizerExtension"),
        )?
        .args(php_array![tagged_locator(
            "html_sanitizer",
            Some("sanitizer"),
            PhpArray::new(),
            true
        )])?;

    services.set(
        Some("twig.extension.httpkernel"),
        Some("Symfony\\Bridge\\Twig\\Extension\\HttpKernelExtension"),
    )?;

    services
        .set(
            Some("twig.runtime.httpkernel"),
            Some("Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime"),
        )?
        .args(php_array![
            service("fragment.handler"),
            service("fragment.uri_generator").ignore_on_invalid(),
        ])?;

    services
        .set(
            Some("twig.extension.httpfoundation"),
            Some("Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension"),
        )?
        .args(php_array![service("url_helper")])?;

    services.set(
        Some("twig.extension.debug"),
        Some("Twig\\Extension\\DebugExtension"),
    )?;

    services
        .set(
            Some("twig.extension.weblink"),
            Some("Symfony\\Bridge\\Twig\\Extension\\WebLinkExtension"),
        )?
        .args(php_array![service("request_stack")])?;

    services
        .set(
            Some("twig.translation.extractor"),
            Some("Symfony\\Bridge\\Twig\\Translation\\TwigExtractor"),
        )?
        .args(php_array![service("twig")])?
        .tag("translation.extractor", php_array!["alias" => "twig"])?;

    services
        .set(
            Some("workflow.twig_extension"),
            Some("Symfony\\Bridge\\Twig\\Extension\\WorkflowExtension"),
        )?
        .args(php_array![service("workflow.registry")])?;

    services
        .set(
            Some("twig.configurator.environment"),
            Some("Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Configurator\\EnvironmentConfigurator"),
        )?
        .args(php_array![
            abstract_arg("date format, set in TwigExtension"),
            abstract_arg("interval format, set in TwigExtension"),
            abstract_arg("timezone, set in TwigExtension"),
            abstract_arg("decimals, set in TwigExtension"),
            abstract_arg("decimal point, set in TwigExtension"),
            abstract_arg("thousands separator, set in TwigExtension"),
        ])?;

    services
        .set(
            Some("twig.runtime_loader"),
            Some("Twig\\RuntimeLoader\\ContainerRuntimeLoader"),
        )?
        .args(php_array![abstract_arg("runtime locator")])?;

    services
        .set(
            Some("twig.runtime.escaper"),
            Some("Twig\\Runtime\\EscaperRuntime"),
        )?
        .args(php_array![abstract_arg("charset, set in TwigExtension")])?
        .tag("twig.runtime", PhpArray::new())?;

    services
        .set(Some("twig.error_renderer.html"), Some(TWIG_ERROR_RENDERER))?
        .decorate(
            Some("error_renderer.html"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service("twig"),
            service("twig.error_renderer.html.inner"),
            inline_service(Some("bool"))
                .factory(php_array![TWIG_ERROR_RENDERER, "isDebug"])?
                .args(php_array![service("request_stack"), param("kernel.debug")])?,
        ])?;

    services
        .set(
            Some("twig.runtime.serializer"),
            Some("Symfony\\Bridge\\Twig\\Extension\\SerializerRuntime"),
        )?
        .args(php_array![service("serializer")])?;

    services.set(
        Some("twig.extension.serializer"),
        Some("Symfony\\Bridge\\Twig\\Extension\\SerializerExtension"),
    )?;

    services
        .set(
            Some("controller.template_attribute_listener"),
            Some("Symfony\\Bridge\\Twig\\EventListener\\TemplateAttributeListener"),
        )?
        .args(php_array![service("twig")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;

    Ok(())
}
