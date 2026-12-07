//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\VirtualRequestStackPass.php:
//! without a virtual request stack, the debug event dispatcher and the
//! debug log processor get the real one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/VirtualRequestStackPass.php

use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference, Result};

/// `VirtualRequestStackPass`.
#[derive(Debug, Clone, Default)]
pub struct VirtualRequestStackPass;

impl VirtualRequestStackPass {
    /// `VirtualRequestStackPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\VirtualRequestStackPass";

    /// `new VirtualRequestStackPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for VirtualRequestStackPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if container.has(".virtual_request_stack") {
            return Ok(());
        }

        if container.has_definition("debug.event_dispatcher") {
            container
                .get_definition("debug.event_dispatcher")?
                .replace_argument(
                    3,
                    Reference::with_behavior("request_stack", InvalidBehavior::Null),
                )?;
        }

        if container.has_definition("debug.log_processor") {
            container
                .get_definition("debug.log_processor")?
                .replace_argument(0, Reference::new("request_stack"))?;
        }

        Ok(())
    }
}
