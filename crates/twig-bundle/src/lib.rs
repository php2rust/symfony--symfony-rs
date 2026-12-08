//! symfony/twig-bundle. So far: its service files (`Resources/config/*.php`,
//! in [`resources::config`]), the `twig` configuration tree and extension,
//! and `AttributeExtensionPass` ([`dependency_injection`]); and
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

use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::Pass;

use crate::dependency_injection::compiler::AttributeExtensionPass;
use crate::dependency_injection::configuration;

const CONFIGURATION_INTERFACE: &str =
    "Symfony\\Component\\Config\\Definition\\ConfigurationInterface";
const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// Declares to `registry` this package's classes that a container build
/// uses, as PHP's autoloader finds them: the extension's `Configuration`
/// (which `Extension::getConfiguration()` reflects) and the compiler
/// passes (whose constructors give the pass, for `new $class()`).
pub fn register_classes(registry: &mut ClassRegistry) {
    for interface in [CONFIGURATION_INTERFACE, COMPILER_PASS_INTERFACE] {
        if registry.class(interface).is_none() {
            registry.add_class(ClassMetadata::interface(interface));
        }
    }
    registry.add_class(
        ClassMetadata::class(configuration::CLASS).with_interfaces(&[CONFIGURATION_INTERFACE]),
    );
    registry.add_class(
        ClassMetadata::class(AttributeExtensionPass::CLASS)
            .with_interfaces(&[COMPILER_PASS_INTERFACE])
            .with_constructor(|_| Ok(Pass::new(AttributeExtensionPass::new()).to_value())),
    );
}
