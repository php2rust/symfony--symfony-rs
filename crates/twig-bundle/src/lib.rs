//! symfony/twig-bundle. So far: [`TwigBundle`], its service files
//! (`Resources/config/*.php`, in [`resources::config`]), the `twig`
//! configuration tree, extension and compiler passes
//! ([`dependency_injection`]); [`TemplateIterator`] and
//! [`cache_warmer::TemplateCacheWarmer`]; and
//! [`register_classes`], what PHP's autoloader knows of this package's
//! classes, for a container's class registry.
//!
//! The bundle wires Twig into the container by class name: it needs no
//! Twig port. The cache warmer calls the `twig` service's methods
//! (`getCache()`, `setCache()`, `load()`) on whatever object the
//! container gives.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod attribute_extension;
pub mod bridge_services;
pub mod cache_warmer;
pub mod command;
pub mod controller;
pub mod dependency_injection;
pub mod extension;
pub mod form_services;
pub mod resources;
pub mod routing;
pub mod services;
mod template_iterator;
mod twig_bundle;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::Pass;
pub use template_iterator::{TEMPLATE_ITERATOR, TemplateIterator};
pub use twig_bundle::TwigBundle;

use crate::cache_warmer::{TEMPLATE_CACHE_WARMER, TemplateCacheWarmer};
use crate::dependency_injection::compiler::{
    AttributeExtensionPass, ExtensionPass, LazyExtensionPass, RuntimeLoaderPass, SafeClassPass,
    TwigEnvironmentPass, TwigLoaderPass,
};
use crate::dependency_injection::configuration;

const SERVICE_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";
const CACHE_WARMER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface";
const ENVIRONMENT: &str = "Twig\\Environment";
const CONFIGURATION_INTERFACE: &str =
    "Symfony\\Component\\Config\\Definition\\ConfigurationInterface";
/// A compiler pass class and its `new $class()`.
type PassClass = (&'static str, fn() -> Pass);

const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// Declares to `registry` this package's classes that a container build
/// uses, as PHP's autoloader finds them: the extension's `Configuration`
/// (which `Extension::getConfiguration()` reflects), the compiler
/// passes (whose constructors give the pass, for `new $class()`),
/// `TemplateCacheWarmer`, a service subscriber (whose
/// `getSubscribedServices()` the container reads), and
/// `TemplateIterator`. The run-time classes keep the metadata the registry
/// already has for them (a recording of PHP's), and gain their
/// constructors.
pub fn register_classes(registry: &mut ClassRegistry) {
    for interface in [
        CONFIGURATION_INTERFACE,
        COMPILER_PASS_INTERFACE,
        SERVICE_SUBSCRIBER_INTERFACE,
        CACHE_WARMER_INTERFACE,
    ] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
    registry.add_class(
        ClassMetadata::class(configuration::CLASS).with_interfaces(&[CONFIGURATION_INTERFACE]),
    );
    register_template_classes(registry);
    let passes: [PassClass; 7] = [
        (AttributeExtensionPass::CLASS, || {
            Pass::new(AttributeExtensionPass::new())
        }),
        (ExtensionPass::CLASS, || Pass::new(ExtensionPass::new())),
        (LazyExtensionPass::CLASS, || {
            Pass::new(LazyExtensionPass::new())
        }),
        (RuntimeLoaderPass::CLASS, || {
            Pass::new(RuntimeLoaderPass::new())
        }),
        (SafeClassPass::CLASS, || Pass::new(SafeClassPass::new())),
        (TwigEnvironmentPass::CLASS, || {
            Pass::new(TwigEnvironmentPass::new())
        }),
        (TwigLoaderPass::CLASS, || Pass::new(TwigLoaderPass::new())),
    ];
    for (class, pass) in passes {
        registry.add_class(
            ClassMetadata::class(class)
                .with_interfaces(&[COMPILER_PASS_INTERFACE])
                .with_constructor(move |_| Ok(pass().to_value())),
        );
    }
    services::register_classes(registry);
    bridge_services::register_classes(registry);
    attribute_extension::register_classes(registry);
    extension::register_classes(registry);
    command::register_classes(registry);
    controller::template_controller::register_classes(registry);
    routing::template_route_processor::register_classes(registry);
    // class_alias(TemplateController::class, 'Symfony\Bundle\FrameworkBundle\Controller\TemplateController')
    registry.add_class_alias(
        controller::template_controller::CLASS,
        "Symfony\\Bundle\\FrameworkBundle\\Controller\\TemplateController",
    );
}

/// Registers `TemplateCacheWarmer` and `TemplateIterator`.
fn register_template_classes(registry: &mut ClassRegistry) {
    // TemplateCacheWarmer::getSubscribedServices()
    let warmer = registry
        .class(TEMPLATE_CACHE_WARMER)
        .map_or_else(
            || {
                ClassMetadata::class(TEMPLATE_CACHE_WARMER)
                    .with_interfaces(&[CACHE_WARMER_INTERFACE, SERVICE_SUBSCRIBER_INTERFACE])
                    .with_file("vendor://symfony/twig-bundle/CacheWarmer/TemplateCacheWarmer.php")
                    .with_method(
                        MethodMetadata::public("getSubscribedServices")
                            .with_static(true)
                            .with_return_type("array")
                            .with_returns(Value::Array(php_array!["twig" => ENVIRONMENT])),
                    )
            },
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let cache = argument(arguments, 2, "cache").filter(|c| !c.is_null());
            Ok(Value::new_object(TemplateCacheWarmer::new(
                argument(arguments, 0, "container").unwrap_or_default(),
                argument(arguments, 1, "iterator").unwrap_or_default(),
                cache,
            )))
        });
    registry.add_class(warmer);
    let iterator = registry
        .class(TEMPLATE_ITERATOR)
        .map_or_else(
            || {
                ClassMetadata::class(TEMPLATE_ITERATOR)
                    .with_interfaces(&["IteratorAggregate", "Traversable"])
                    .with_file("vendor://symfony/twig-bundle/TemplateIterator.php")
            },
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let paths = match argument(arguments, 1, "paths") {
                Some(Value::Array(paths)) => paths,
                _ => PhpArray::new(),
            };
            let default_path = argument(arguments, 2, "defaultPath")
                .filter(|p| !p.is_null())
                .map(|p| text(&p));
            let name_patterns = match argument(arguments, 3, "namePatterns") {
                Some(Value::Array(patterns)) => patterns.values().map(text).collect(),
                _ => Vec::new(),
            };
            Ok(Value::new_object(TemplateIterator::new(
                argument(arguments, 0, "kernel").unwrap_or_default(),
                paths,
                default_path,
                name_patterns,
                argument(arguments, 4, "formThemesPath")
                    .filter(|p| !p.is_null())
                    .map(|p| text(&p)),
                match argument(arguments, 5, "formThemes") {
                    Some(Value::Array(themes)) => themes.values().map(text).collect(),
                    _ => Vec::new(),
                },
            )))
        });
    registry.add_class(iterator);
}

/// A constructor argument, by position or by name.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}
