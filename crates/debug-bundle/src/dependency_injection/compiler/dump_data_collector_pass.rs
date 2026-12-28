//! Port of Symfony\Bundle\DebugBundle\DependencyInjection\Compiler\DumpDataCollectorPass.php:
//! sets the request stack and the runtime mode arguments of the
//! `data_collector.dump` service.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/debug-bundle DependencyInjection/Compiler/DumpDataCollectorPass.php

use php2rs_compatibility_tools::value::Value;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

/// `WebDebugToolbarListener::DISABLED`. The value is copied here so that
/// this crate does not depend on the web-profiler-bundle crate, as
/// the PHP bundle does not require it.
const TOOLBAR_DISABLED: i64 = 1;

/// `class DumpDataCollectorPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DumpDataCollectorPass;

impl DumpDataCollectorPass {
    /// `DumpDataCollectorPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\DebugBundle\\DependencyInjection\\Compiler\\DumpDataCollectorPass";

    /// `new DumpDataCollectorPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for DumpDataCollectorPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("data_collector.dump") {
            return Ok(());
        }

        let definition = container.get_definition("data_collector.dump")?;

        if !container.has(".virtual_request_stack") {
            definition.replace_argument(3, Reference::new("request_stack"))?;
        }

        let toolbar_disabled = !container.has_parameter("web_profiler.debug_toolbar.mode")
            || matches!(
                container.get_parameter("web_profiler.debug_toolbar.mode")?,
                Value::Int(TOOLBAR_DISABLED)
            );
        if toolbar_disabled {
            definition.replace_argument(3, Value::Null)?;
        }

        if !container.has_parameter("kernel.runtime_mode.web") {
            definition.replace_argument(5, Value::Null)?;
        }

        Ok(())
    }
}
