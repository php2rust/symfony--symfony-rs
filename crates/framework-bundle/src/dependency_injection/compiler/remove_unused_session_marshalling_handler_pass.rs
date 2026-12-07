//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\RemoveUnusedSessionMarshallingHandlerPass.php:
//! removes the session marshalling handler unless a service decorates
//! the session marshaller.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/RemoveUnusedSessionMarshallingHandlerPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `RemoveUnusedSessionMarshallingHandlerPass`.
#[derive(Debug, Clone, Default)]
pub struct RemoveUnusedSessionMarshallingHandlerPass;

impl RemoveUnusedSessionMarshallingHandlerPass {
    /// `RemoveUnusedSessionMarshallingHandlerPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\RemoveUnusedSessionMarshallingHandlerPass";

    /// `new RemoveUnusedSessionMarshallingHandlerPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for RemoveUnusedSessionMarshallingHandlerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("session.marshalling_handler") {
            return Ok(());
        }

        let is_marshaller_decorated = container.get_definitions().values().any(|definition| {
            definition
                .decorated_service()
                .is_some_and(|decorated| decorated.id == "session.marshaller")
        });

        if !is_marshaller_decorated {
            container.remove_definition("session.marshalling_handler");
        }
        Ok(())
    }
}
