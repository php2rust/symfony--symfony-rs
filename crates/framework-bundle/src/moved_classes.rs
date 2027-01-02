//! The classes of `FrameworkBundle` that 8.2 moved to the components.
//!
//! PHP keeps each old name as a file that reports the deprecation when the
//! name is loaded first, and a `class_alias()` of the component's class.
//! Here the old names are aliases in the class registry
//! ([`register_aliases`]), and what loading an old name reports is
//! [`trigger_class_deprecation`]. The Rust types are the components' own;
//! the modules of this crate give them under their old paths too.
//!
//! `CachePoolClearCommand`, `TranslationDebugCommand` and
//! `TranslationExtractCommand` are subclasses upstream, which only turn the
//! kernel that the old constructors took into a closure: here they are
//! aliases with the component's constructor.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/AbstractPhpFileCacheWarmer.php CacheWarmer/CachePoolClearerCacheWarmer.php CacheWarmer/RouterCacheWarmer.php CacheWarmer/SerializerCacheWarmer.php CacheWarmer/TranslationsCacheWarmer.php CacheWarmer/ValidatorCacheWarmer.php Command/CachePoolClearCommand.php Command/CachePoolDeleteCommand.php Command/CachePoolInvalidateTagsCommand.php Command/CachePoolListCommand.php Command/CachePoolPruneCommand.php Command/RouterMatchCommand.php Command/TranslationDebugCommand.php Command/TranslationExtractCommand.php Controller/RedirectController.php Controller/TemplateController.php DependencyInjection/Compiler/AssetsContextPass.php DependencyInjection/Compiler/TranslationLintCommandPass.php DependencyInjection/Compiler/TranslationUpdateCommandPass.php Routing/Attribute/AsRoutingConditionService.php Routing/AttributeRouteControllerLoader.php Routing/DelegatingLoader.php Routing/RedirectableCompiledUrlMatcher.php Routing/Router.php Translation/Translator.php

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_deprecation_contracts::trigger_deprecation;

/// The namespace of the old names.
const NAMESPACE: &str = "Symfony\\Bundle\\FrameworkBundle\\";

/// The moved classes: the old name, without its namespace, and the class
/// that replaces it.
const MOVED: &[(&str, &str)] = &[
    (
        "CacheWarmer\\AbstractPhpFileCacheWarmer",
        "Symfony\\Component\\Cache\\CacheWarmer\\AbstractPhpFileCacheWarmer",
    ),
    (
        "CacheWarmer\\CachePoolClearerCacheWarmer",
        "Symfony\\Component\\Cache\\CacheWarmer\\CachePoolClearerCacheWarmer",
    ),
    (
        "CacheWarmer\\RouterCacheWarmer",
        "Symfony\\Component\\Routing\\CacheWarmer\\RouterCacheWarmer",
    ),
    (
        "CacheWarmer\\SerializerCacheWarmer",
        "Symfony\\Component\\Serializer\\CacheWarmer\\SerializerCacheWarmer",
    ),
    (
        "CacheWarmer\\TranslationsCacheWarmer",
        "Symfony\\Component\\Translation\\CacheWarmer\\TranslationsCacheWarmer",
    ),
    (
        "CacheWarmer\\ValidatorCacheWarmer",
        "Symfony\\Component\\Validator\\CacheWarmer\\ValidatorCacheWarmer",
    ),
    (
        "Command\\CachePoolClearCommand",
        "Symfony\\Component\\Cache\\Command\\CachePoolClearCommand",
    ),
    (
        "Command\\CachePoolDeleteCommand",
        "Symfony\\Component\\Cache\\Command\\CachePoolDeleteCommand",
    ),
    (
        "Command\\CachePoolInvalidateTagsCommand",
        "Symfony\\Component\\Cache\\Command\\CachePoolInvalidateTagsCommand",
    ),
    (
        "Command\\CachePoolListCommand",
        "Symfony\\Component\\Cache\\Command\\CachePoolListCommand",
    ),
    (
        "Command\\CachePoolPruneCommand",
        "Symfony\\Component\\Cache\\Command\\CachePoolPruneCommand",
    ),
    (
        "Command\\RouterMatchCommand",
        "Symfony\\Component\\Routing\\Command\\RouterMatchCommand",
    ),
    (
        "Command\\TranslationDebugCommand",
        "Symfony\\Component\\Translation\\Command\\TranslationDebugCommand",
    ),
    (
        "Command\\TranslationExtractCommand",
        "Symfony\\Component\\Translation\\Command\\TranslationExtractCommand",
    ),
    (
        "Controller\\RedirectController",
        "Symfony\\Component\\Routing\\Controller\\RedirectController",
    ),
    (
        "Controller\\TemplateController",
        "Symfony\\Bundle\\TwigBundle\\Controller\\TemplateController",
    ),
    (
        "DependencyInjection\\Compiler\\AssetsContextPass",
        "Symfony\\Component\\Asset\\DependencyInjection\\AssetsContextPass",
    ),
    (
        "DependencyInjection\\Compiler\\TranslationLintCommandPass",
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslationLintCommandPass",
    ),
    (
        "DependencyInjection\\Compiler\\TranslationUpdateCommandPass",
        "Symfony\\Component\\Translation\\DependencyInjection\\TranslationUpdateCommandPass",
    ),
    (
        "Routing\\Attribute\\AsRoutingConditionService",
        "Symfony\\Component\\Routing\\Attribute\\AsRoutingConditionService",
    ),
    (
        "Routing\\AttributeRouteControllerLoader",
        "Symfony\\Component\\Routing\\Loader\\AttributeRouteControllerLoader",
    ),
    (
        "Routing\\DelegatingLoader",
        "Symfony\\Component\\Routing\\Loader\\DelegatingLoader",
    ),
    (
        "Routing\\RedirectableCompiledUrlMatcher",
        "Symfony\\Component\\Routing\\Matcher\\RedirectableCompiledUrlMatcher",
    ),
    (
        "Routing\\Router",
        "Symfony\\Component\\Routing\\DependencyInjection\\Router",
    ),
    (
        "Translation\\Translator",
        "Symfony\\Component\\Translation\\DependencyInjection\\Translator",
    ),
];

/// The old name of a class without the bundle's namespace, or `None` when
/// `class` is not one of the bundle's.
fn short_name(class: &str) -> Option<&str> {
    class
        .trim_start_matches('\\')
        .split_at_checked(NAMESPACE.len())
        .filter(|(namespace, _)| namespace.eq_ignore_ascii_case(NAMESPACE))
        .map(|(_, name)| name)
}

/// The class that replaces the moved class `class`.
pub fn replacement(class: &str) -> Option<&'static str> {
    let name = short_name(class)?;
    MOVED
        .iter()
        .find(|(moved, _)| moved.eq_ignore_ascii_case(name))
        .map(|(_, replacement)| *replacement)
}

/// What loading the old name `class` first reports. Nothing for a name
/// that is not a moved class.
pub fn trigger_class_deprecation(class: &str) {
    let (Some(name), Some(replacement)) = (short_name(class), replacement(class)) else {
        return;
    };
    let class = format!("{NAMESPACE}{name}");
    let message = match name {
        "Controller\\RedirectController" => format!(
            "The \"{class}\" class is deprecated, use the \"redirect_to_route\" or \"redirect_to\" routing option instead."
        ),
        "Controller\\TemplateController" => format!(
            "The \"{class}\" class is deprecated, use the \"template\" routing option instead."
        ),
        _ => format!("The \"{class}\" class is deprecated, use \"{replacement}\" instead."),
    };
    trigger_deprecation(b"symfony/framework-bundle", b"8.2", message.as_bytes());
}

/// The `class_alias()` of each moved class. An alias names no class when
/// the registry lacks the class that replaces it.
pub fn register_aliases(registry: &mut ClassRegistry) {
    for (name, replacement) in MOVED {
        registry.add_class_alias(replacement, &format!("{NAMESPACE}{name}"));
    }
    // HttpKernel's alias of the interface, which `ErrorDumpCommand` names.
    registry.add_class_alias(
        "Symfony\\Component\\DependencyInjection\\ServicesResetterInterface",
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\ServicesResetterInterface",
    );
}
