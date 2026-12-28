//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\FindCommandBundlesPass.php:
//! lists the bundles that override the deprecated
//! `Bundle::registerCommands()` method, so that the console instantiates
//! only those instead of all of them. To be removed in Symfony 9.0.
//!
//! The reflection of the bundle classes is the class registry's: a bundle
//! overrides the method when the registry's metadata of its class (or of
//! one of its parents) declares `registerCommands`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/FindCommandBundlesPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ClassRegistry, ContainerBuilder, Result};

use crate::string_of;

/// `Bundle::class`.
const BUNDLE: &str = "Symfony\\Component\\HttpKernel\\Bundle\\Bundle";

/// `FindCommandBundlesPass`.
#[derive(Debug, Clone, Default)]
pub struct FindCommandBundlesPass;

impl FindCommandBundlesPass {
    /// `FindCommandBundlesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\FindCommandBundlesPass";

    /// `new FindCommandBundlesPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `is_subclass_of($class, Bundle::class) && Bundle::class !== new
/// \ReflectionMethod($class, 'registerCommands')->getDeclaringClass()->getName()`.
fn overrides_register_commands(registry: &ClassRegistry, class: &str) -> bool {
    if class.eq_ignore_ascii_case(BUNDLE) || !registry.is_a(class, BUNDLE) {
        return false;
    }
    registry
        .class(class)
        .and_then(|metadata| registry.find_method(&metadata, "registerCommands"))
        .is_some_and(|(declaring, _)| !declaring.eq_ignore_ascii_case(BUNDLE))
}

impl CompilerPassInterface for FindCommandBundlesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let registry = container.class_registry();
        let bundles = container.get_parameter("kernel.bundles")?;
        let bundles = PhpArray::list(
            bundles
                .as_array()
                .into_iter()
                .flatten()
                .filter(|(_, class)| overrides_register_commands(&registry, &string_of(class)))
                .map(|(name, _)| name.to_value()),
        );

        container.set_parameter("console.command.bundles", Value::Array(bundles))
    }
}
