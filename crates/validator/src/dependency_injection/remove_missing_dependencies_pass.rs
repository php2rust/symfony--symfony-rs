//! Port of Symfony\Component\Validator\DependencyInjection\RemoveMissingDependenciesPass.php:
//! wires what only another bundle can provide, and drops the services that
//! would be left dangling.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator DependencyInjection/RemoveMissingDependenciesPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

const OWN_DOMAIN: &str = ".validator.translation_domain";

/// `class RemoveMissingDependenciesPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveMissingDependenciesPass;

impl RemoveMissingDependenciesPass {
    /// `RemoveMissingDependenciesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\DependencyInjection\\RemoveMissingDependenciesPass";

    /// `new RemoveMissingDependenciesPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RemoveMissingDependenciesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.has_parameter(OWN_DOMAIN) {
            // FrameworkBundle defaults this parameter for the services that
            // reference it whether or not validation is enabled, and which
            // extension is loaded first is not something to depend on
            let domain = container.get_parameter(OWN_DOMAIN)?;
            container.set_parameter("validator.translation_domain", domain)?;
            container.get_parameter_bag_mut().remove(OWN_DOMAIN)?;
        }

        if !container.has_definition("validator.mapping.cache.adapter")
            && container.has_definition("validator.builder")
        {
            container
                .get_definition("validator.builder")?
                .remove_method_call("setMappingCache");
        }
        Ok(())
    }
}
