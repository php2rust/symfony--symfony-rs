//! The `DependencyInjection` namespace (feature `dependency-injection`):
//! the compiler passes `FrameworkBundle` adds, the reader of the
//! `#[AsWorkflow]` classes, and the run-time
//! constructors of the workflow classes a container builds
//! ([`services`]).
//!
//! Upstream: none

pub mod attribute_reader;
pub mod services;
pub mod workflow_debug_pass;
pub mod workflow_guard_listener_pass;
pub mod workflow_validator_pass;

pub use attribute_reader::AttributeReader;
pub use workflow_debug_pass::WorkflowDebugPass;
pub use workflow_guard_listener_pass::WorkflowGuardListenerPass;
pub use workflow_validator_pass::WorkflowValidatorPass;

/// `Symfony\Component\DependencyInjection\Compiler\CompilerPassInterface`.
pub(crate) const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";
