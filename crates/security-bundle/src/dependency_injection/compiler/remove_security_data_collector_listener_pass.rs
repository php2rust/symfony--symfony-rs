//! Port of RemoveSecurityDataCollectorListenerPass.php: removes
//! the listener that feeds the security data collector when the profiler is
//! not enabled.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/RemoveSecurityDataCollectorListenerPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::pass;

pass!(
    /// `final class RemoveSecurityDataCollectorListenerPass implements CompilerPassInterface`.
    RemoveSecurityDataCollectorListenerPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\RemoveSecurityDataCollectorListenerPass"
);

impl CompilerPassInterface for RemoveSecurityDataCollectorListenerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("profiler") {
            container.remove_definition("data_collector.security.listener");
        }
        Ok(())
    }
}
