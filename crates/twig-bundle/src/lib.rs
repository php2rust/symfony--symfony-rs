//! symfony/twig-bundle. So far: [`TwigBundle`], its service files
//! (`Resources/config/*.php`, in [`resources::config`]), the `twig`
//! configuration tree, extension and compiler passes
//! ([`dependency_injection`]); and
//! [`register_classes`], what PHP's autoloader knows of this package's
//! classes, for a container's class registry.
//!
//! The bundle wires Twig into the container by class name: it runs no
//! template, so it needs no Twig port, only symfony-dependency-injection.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod dependency_injection;
pub mod resources;
mod twig_bundle;

use php_value::{Value, php_array};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::Pass;
pub use twig_bundle::TwigBundle;

use crate::dependency_injection::compiler::{
    AttributeExtensionPass, ExtensionPass, RuntimeLoaderPass, SafeClassPass, TwigEnvironmentPass,
    TwigLoaderPass,
};
use crate::dependency_injection::configuration;

const SERVICE_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";
const CACHE_WARMER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface";
/// `TemplateCacheWarmer::class`.
const TEMPLATE_CACHE_WARMER: &str = "Symfony\\Bundle\\TwigBundle\\CacheWarmer\\TemplateCacheWarmer";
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
/// passes (whose constructors give the pass, for `new $class()`) and
/// `TemplateCacheWarmer`, a service subscriber (whose
/// `getSubscribedServices()` the container reads).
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
    // TemplateCacheWarmer::getSubscribedServices()
    registry.add_class(
        ClassMetadata::class(TEMPLATE_CACHE_WARMER)
            .with_interfaces(&[CACHE_WARMER_INTERFACE, SERVICE_SUBSCRIBER_INTERFACE])
            .with_file("vendor://symfony/twig-bundle/CacheWarmer/TemplateCacheWarmer.php")
            .with_method(
                MethodMetadata::public("getSubscribedServices")
                    .with_static(true)
                    .with_return_type("array")
                    .with_returns(Value::Array(php_array!["twig" => ENVIRONMENT])),
            ),
    );
    let passes: [PassClass; 6] = [
        (AttributeExtensionPass::CLASS, || {
            Pass::new(AttributeExtensionPass::new())
        }),
        (ExtensionPass::CLASS, || Pass::new(ExtensionPass::new())),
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
}
