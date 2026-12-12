//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\CleanRememberMeVerifierPass.php:
//! removes the token verifier cache when there is no system cache.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/CleanRememberMeVerifierPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::pass;

pass!(
    /// `class CleanRememberMeVerifierPass implements CompilerPassInterface`.
    CleanRememberMeVerifierPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\CleanRememberMeVerifierPass"
);

impl CompilerPassInterface for CleanRememberMeVerifierPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("cache.system") {
            container.remove_definition("cache.security_token_verifier");
        }
        Ok(())
    }
}
