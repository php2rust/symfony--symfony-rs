//! The service definitions of `Resources/config/twig.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle Resources/config/twig.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, tagged_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const APP_VARIABLE: &str = "Symfony\\Bridge\\Twig\\AppVariable";
const ASSET_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\AssetExtension";
const BINARY_OPERATOR_EXPRESSION_PARSER: &str =
    "Twig\\ExpressionParser\\Infix\\BinaryOperatorExpressionParser";
const CHAIN_CACHE: &str = "Twig\\Cache\\ChainCache";
const CHAIN_LOADER: &str = "Twig\\Loader\\ChainLoader";
const CONTAINER_INTERFACE: &str = "Psr\\Container\\ContainerInterface";
const CONTAINER_RUNTIME_LOADER: &str = "Twig\\RuntimeLoader\\ContainerRuntimeLoader";
const CORE_EXTENSION: &str = "Twig\\Extension\\CoreExtension";
const DEBUG_EXTENSION: &str = "Twig\\Extension\\DebugExtension";
const EMOJI_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\EmojiExtension";
const EMOJI_TRANSLITERATOR: &str = "Symfony\\Component\\Emoji\\EmojiTransliterator";
const ENVIRONMENT: &str = "Twig\\Environment";
const ENVIRONMENT_CONFIGURATOR: &str =
    "Symfony\\Bundle\\TwigBundle\\DependencyInjection\\Configurator\\EnvironmentConfigurator";
const ESCAPER_EXTENSION: &str = "Twig\\Extension\\EscaperExtension";
const ESCAPER_RUNTIME: &str = "Twig\\Runtime\\EscaperRuntime";
const EXPRESSION: &str = "Symfony\\Component\\ExpressionLanguage\\Expression";
const EXPRESSION_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\ExpressionExtension";
const EXTENSION_SET: &str = "Twig\\ExtensionSet";
const FILESYSTEM_CACHE: &str = "Twig\\Cache\\FilesystemCache";
const FILESYSTEM_LOADER: &str = "Twig\\Loader\\FilesystemLoader";
const HTML_SANITIZER_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\HtmlSanitizerExtension";
const HTTP_FOUNDATION_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension";
const HTTP_KERNEL_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpKernelExtension";
const HTTP_KERNEL_RUNTIME: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpKernelRuntime";
const OPTIMIZER_EXTENSION: &str = "Twig\\Extension\\OptimizerExtension";
const PACKAGES: &str = "Symfony\\Component\\Asset\\Packages";
const PROFILE: &str = "Twig\\Profiler\\Profile";
const PROFILER_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\ProfilerExtension";
const READ_ONLY_FILESYSTEM_CACHE: &str = "Twig\\Cache\\ReadOnlyFilesystemCache";
const ROUTING_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\RoutingExtension";
const SERIALIZER_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\SerializerExtension";
const SERIALIZER_RUNTIME: &str = "Symfony\\Bridge\\Twig\\Extension\\SerializerRuntime";
const STAGING_EXTENSION: &str = "Twig\\Extension\\StagingExtension";
const STOPWATCH_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\StopwatchExtension";
const TEMPLATE: &str = "Twig\\Template";
const TEMPLATE_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Bridge\\Twig\\EventListener\\TemplateAttributeListener";
const TEMPLATE_CACHE_WARMER: &str = "Symfony\\Bundle\\TwigBundle\\CacheWarmer\\TemplateCacheWarmer";
const TEMPLATE_CONTROLLER: &str = "Symfony\\Bundle\\TwigBundle\\Controller\\TemplateController";
const TEMPLATE_ITERATOR: &str = "Symfony\\Bundle\\TwigBundle\\TemplateIterator";
const TEMPLATE_WRAPPER: &str = "Twig\\TemplateWrapper";
const TRANSLATION_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\TranslationExtension";
const TWIG_DATA_COLLECTOR: &str = "Symfony\\Bridge\\Twig\\DataCollector\\TwigDataCollector";
const TWIG_ERROR_RENDERER: &str = "Symfony\\Bridge\\Twig\\ErrorRenderer\\TwigErrorRenderer";
const TWIG_EXTRACTOR: &str = "Symfony\\Bridge\\Twig\\Translation\\TwigExtractor";
const URL_GENERATOR_INTERFACE: &str =
    "Symfony\\Component\\Routing\\Generator\\UrlGeneratorInterface";
const WEB_LINK_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\WebLinkExtension";
const WORKFLOW: &str = "Symfony\\Component\\Workflow\\Workflow";
const WORKFLOW_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\WorkflowExtension";
const YAML: &str = "Symfony\\Component\\Yaml\\Yaml";
const YAML_EXTENSION: &str = "Symfony\\Bridge\\Twig\\Extension\\YamlExtension";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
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
        ])?
        .tag("container.preload", php_array!["class" => FILESYSTEM_CACHE])?
        .tag("container.preload", php_array!["class" => CORE_EXTENSION])?
        .tag(
            "container.preload",
            php_array!["class" => ESCAPER_EXTENSION],
        )?
        .tag(
            "container.preload",
            php_array!["class" => OPTIMIZER_EXTENSION],
        )?
        .tag(
            "container.preload",
            php_array!["class" => STAGING_EXTENSION],
        )?
        .tag(
            "container.preload",
            php_array!["class" => BINARY_OPERATOR_EXPRESSION_PARSER],
        )?
        .tag("container.preload", php_array!["class" => EXTENSION_SET])?
        .tag("container.preload", php_array!["class" => TEMPLATE])?
        .tag("container.preload", php_array!["class" => TEMPLATE_WRAPPER])?
        .tag("kernel.reset", php_array!["method" => "?resetGlobals"])?;
    services.alias(ENVIRONMENT, "twig")?;
    services
        .set(Some("twig.app_variable"), Some(APP_VARIABLE))?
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
        .set(Some("twig.template_iterator"), Some(TEMPLATE_ITERATOR))?
        .args(php_array![
            service("kernel"),
            abstract_arg("Twig paths"),
            param("twig.default_path"),
            abstract_arg("File name pattern"),
            Value::Null,
            param("twig.form.resources")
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
            Some(READ_ONLY_FILESYSTEM_CACHE),
        )?
        .args(php_array!["%kernel.build_dir%/twig"])?;
    services
        .set(
            Some("twig.template_cache.warmup_cache"),
            Some(FILESYSTEM_CACHE),
        )?
        .args(php_array!["%kernel.build_dir%/twig"])?;
    services
        .set(Some("twig.template_cache.chain"), Some(CHAIN_CACHE))?
        .args(php_array![php_array![
            service("twig.template_cache.readonly_cache"),
            service("twig.template_cache.runtime_cache")
        ]])?;
    services
        .set(
            Some("twig.template_cache_warmer"),
            Some(TEMPLATE_CACHE_WARMER),
        )?
        .args(php_array![
            service(CONTAINER_INTERFACE),
            service("twig.template_iterator"),
            service("twig.template_cache.warmup_cache")
        ])?
        .tag("kernel.cache_warmer", PhpArray::new())?
        .tag("container.service_subscriber", php_array!["id" => "twig"])?;
    services
        .set(
            Some("twig.loader.native_filesystem"),
            Some(FILESYSTEM_LOADER),
        )?
        .args(php_array![PhpArray::new(), param("kernel.project_dir")])?
        .tag("twig.loader", PhpArray::new())?;
    services.set(Some("twig.loader.chain"), Some(CHAIN_LOADER))?;
    services
        .set(Some("twig.extension.profiler"), Some(PROFILER_EXTENSION))?
        .args(php_array![
            service("twig.profile"),
            service("debug.stopwatch").ignore_on_invalid()
        ])?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        )?;
    services.set(Some("twig.profile"), Some(PROFILE))?;
    services.set(Some("data_collector.twig"), Some(TWIG_DATA_COLLECTOR))?.args(php_array![service("twig.profile"), service("twig")])?.tag("data_collector", php_array!["template" => "@WebProfiler/Collector/twig.html.twig", "id" => "twig", "priority" => 257])?;
    services
        .set(Some("twig.extension.trans"), Some(TRANSLATION_EXTENSION))?
        .args(php_array![
            service("translator").null_on_invalid(),
            Value::Null,
            service("translator.html").null_on_invalid()
        ])?
        .tag("twig.extension", PhpArray::new())?;
    services
        .set(Some("twig.extension.assets"), Some(ASSET_EXTENSION))?
        .args(php_array![service("assets.packages")])?
        .tag(
            "container.remove_if_missing",
            php_array!["class" => PACKAGES],
        )?;
    services
        .set(Some("twig.extension.routing"), Some(ROUTING_EXTENSION))?
        .args(php_array![service("router")])?
        .tag(
            "container.remove_if_missing",
            php_array!["class" => URL_GENERATOR_INTERFACE],
        )?;
    services
        .set(Some("twig.extension.yaml"), Some(YAML_EXTENSION))?
        .tag("container.remove_if_missing", php_array!["class" => YAML])?;
    services
        .set(
            Some("twig.extension.debug.stopwatch"),
            Some(STOPWATCH_EXTENSION),
        )?
        .args(php_array![
            service("debug.stopwatch").ignore_on_invalid(),
            param("kernel.debug")
        ])?;
    services
        .set(
            Some("twig.extension.expression"),
            Some(EXPRESSION_EXTENSION),
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["class" => EXPRESSION],
        )?;
    services
        .set(Some("twig.extension.emoji"), Some(EMOJI_EXTENSION))?
        .tag(
            "container.remove_if_missing",
            php_array!["class" => "Transliterator"],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["class" => EMOJI_TRANSLITERATOR],
        )?;
    services
        .set(
            Some("twig.extension.htmlsanitizer"),
            Some(HTML_SANITIZER_EXTENSION),
        )?
        .args(php_array![tagged_locator(
            "html_sanitizer",
            Some("sanitizer"),
            PhpArray::new(),
            true
        )])?;
    services.set(
        Some("twig.extension.httpkernel"),
        Some(HTTP_KERNEL_EXTENSION),
    )?;
    services
        .set(Some("twig.runtime.httpkernel"), Some(HTTP_KERNEL_RUNTIME))?
        .args(php_array![
            service("fragment.handler"),
            service("fragment.uri_generator").ignore_on_invalid()
        ])?;
    services
        .set(
            Some("twig.extension.httpfoundation"),
            Some(HTTP_FOUNDATION_EXTENSION),
        )?
        .args(php_array![
            service("url_helper"),
            service("uri_signer").null_on_invalid()
        ])?;
    services.set(Some("twig.extension.debug"), Some(DEBUG_EXTENSION))?;
    services
        .set(Some("twig.extension.weblink"), Some(WEB_LINK_EXTENSION))?
        .args(php_array![service("request_stack")])?;
    services
        .set(Some("twig.translation.extractor"), Some(TWIG_EXTRACTOR))?
        .args(php_array![service("twig")])?
        .tag("translation.extractor", php_array!["alias" => "twig"])?;
    services
        .set(Some("workflow.twig_extension"), Some(WORKFLOW_EXTENSION))?
        .args(php_array![service("workflow.registry")])?
        .tag(
            "container.remove_if_missing",
            php_array!["class" => WORKFLOW],
        )?
        .tag(
            "container.remove_if_missing",
            php_array!["service" => "workflow.registry"],
        )?;
    services
        .set(
            Some("twig.configurator.environment"),
            Some(ENVIRONMENT_CONFIGURATOR),
        )?
        .args(php_array![
            abstract_arg("date format, set in TwigExtension"),
            abstract_arg("interval format, set in TwigExtension"),
            abstract_arg("timezone, set in TwigExtension"),
            abstract_arg("decimals, set in TwigExtension"),
            abstract_arg("decimal point, set in TwigExtension"),
            abstract_arg("thousands separator, set in TwigExtension")
        ])?;
    services
        .set(Some("twig.runtime_loader"), Some(CONTAINER_RUNTIME_LOADER))?
        .args(php_array![abstract_arg("runtime locator")])?;
    services
        .set(Some("twig.runtime.escaper"), Some(ESCAPER_RUNTIME))?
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
                .args(php_array![service("request_stack"), param("kernel.debug")])?
        ])?;
    services
        .set(Some("twig.runtime.serializer"), Some(SERIALIZER_RUNTIME))?
        .args(php_array![service("serializer")])?;
    services.set(
        Some("twig.extension.serializer"),
        Some(SERIALIZER_EXTENSION),
    )?;
    services
        .set(
            Some("controller.template_attribute_listener"),
            Some(TEMPLATE_ATTRIBUTE_LISTENER),
        )?
        .args(php_array![service("twig")])?
        .tag("kernel.event_subscriber", PhpArray::new())?;
    services
        .set(Some(TEMPLATE_CONTROLLER), None)?
        .args(php_array![service("twig")])?
        .public()?;
    services
        .alias(
            "Symfony\\Bundle\\FrameworkBundle\\Controller\\TemplateController",
            TEMPLATE_CONTROLLER,
        )?
        .public()
        .deprecate(
            "symfony/twig-bundle",
            "8.2",
            concat!(
                "The \"%alias_id%\" service is deprecated, use the \"template\" ",
                "routing option instead."
            ),
        )?;

    Ok(())
}
