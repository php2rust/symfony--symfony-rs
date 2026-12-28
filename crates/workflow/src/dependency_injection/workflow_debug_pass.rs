//! Port of Symfony\Component\Workflow\DependencyInjection\WorkflowDebugPass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow DependencyInjection/WorkflowDebugPass.php

use php2rs_compatibility_tools::value::php_array;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference, Result};

/// `TraceableWorkflow::class`.
const TRACEABLE_WORKFLOW: &str = "Symfony\\Component\\Workflow\\Debug\\TraceableWorkflow";

/// `class WorkflowDebugPass implements CompilerPassInterface`: decorates
/// each workflow with a `TraceableWorkflow`, when the `Stopwatch` is
/// available.
#[derive(Debug, Clone, Copy, Default)]
pub struct WorkflowDebugPass;

impl WorkflowDebugPass {
    /// `WorkflowDebugPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\DependencyInjection\\WorkflowDebugPass";

    /// `new WorkflowDebugPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for WorkflowDebugPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("debug.stopwatch") {
            return Ok(());
        }

        let tagged = container.find_tagged_service_ids("workflow", false)?;
        for (id, _) in tagged.iter() {
            let definition =
                container.register(&format!("debug.{id}"), Some(TRACEABLE_WORKFLOW))?;
            definition.set_decorated_service(Some(id), None, 0, InvalidBehavior::Exception)?;
            definition.set_arguments(php_array![
                Reference::new(format!("debug.{id}.inner").as_str()),
                Reference::new("debug.stopwatch"),
                Reference::with_behavior(
                    "profiler.is_disabled_state_checker",
                    InvalidBehavior::Ignore
                ),
            ]);
            definition.add_tag("kernel.reset", php_array!["method" => "reset"]);
        }
        Ok(())
    }
}
