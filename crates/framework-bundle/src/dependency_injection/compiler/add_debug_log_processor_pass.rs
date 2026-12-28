//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\AddDebugLogProcessorPass.php:
//! with the profiler, Monolog's logger prototype and the debug log
//! processor, the prototype is configured to push the debug logger.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/AddDebugLogProcessorPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `AddDebugLogProcessorPass`.
#[derive(Debug, Clone, Default)]
pub struct AddDebugLogProcessorPass;

impl AddDebugLogProcessorPass {
    /// `AddDebugLogProcessorPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\AddDebugLogProcessorPass";

    /// `new AddDebugLogProcessorPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for AddDebugLogProcessorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("profiler") {
            return Ok(());
        }
        if !container.has_definition("monolog.logger_prototype") {
            return Ok(());
        }
        if !container.has_definition("debug.log_processor") {
            return Ok(());
        }

        container
            .get_definition("monolog.logger_prototype")?
            .set_configurator(Value::Array(PhpArray::list([
                Value::from(Reference::new("debug.debug_logger_configurator")),
                Value::from("pushDebugLogger"),
            ])));
        Ok(())
    }
}
