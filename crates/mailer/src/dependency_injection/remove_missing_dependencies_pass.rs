//! Port of
//! Symfony\Component\Mailer\DependencyInjection\RemoveMissingDependenciesPass.php:
//! drops the services that the container cannot wire.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer DependencyInjection/RemoveMissingDependenciesPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference, Result};

const LISTENER: &str = "mailer.message_logger_listener";

/// `RemoveMissingDependenciesPass`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveMissingDependenciesPass;

impl RemoveMissingDependenciesPass {
    /// `RemoveMissingDependenciesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\DependencyInjection\\RemoveMissingDependenciesPass";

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
        if !container.has_definition(LISTENER) || container.has("test.client") {
            // the test assertions read the listener directly, so it must keep collecting unconditionally
            return Ok(());
        }

        // the listener keeps every one of them for the lifetime of the process, so let it skip
        // the messages nobody will collect
        container.get_definition(LISTENER)?.set_argument(
            0,
            Reference::with_behavior("profiler.is_disabled_state_checker", InvalidBehavior::Null),
        );
        Ok(())
    }
}
