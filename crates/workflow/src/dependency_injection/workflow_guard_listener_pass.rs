//! Port of Symfony\Component\Workflow\DependencyInjection\WorkflowGuardListenerPass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow DependencyInjection/WorkflowGuardListenerPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, Result};

/// `class WorkflowGuardListenerPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WorkflowGuardListenerPass;

impl WorkflowGuardListenerPass {
    /// `WorkflowGuardListenerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\DependencyInjection\\WorkflowGuardListenerPass";

    /// `new WorkflowGuardListenerPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for WorkflowGuardListenerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_parameter("workflow.has_guard_listeners") {
            return Ok(());
        }

        container
            .get_parameter_bag_mut()
            .remove("workflow.has_guard_listeners")?;

        let services_needed = [
            "security.token_storage",
            "security.authorization_checker",
            "security.authentication.trust_resolver",
            "security.role_hierarchy",
        ];

        for service in services_needed {
            if !container.has(service) {
                return Err(Error::logic(format!(
                    "The \"{service}\" service is needed to be able to use the workflow guard listener."
                )));
            }
        }
        Ok(())
    }
}
