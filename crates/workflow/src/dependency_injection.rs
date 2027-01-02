//! The `DependencyInjection` namespace (feature `dependency-injection`):
//! the compiler passes of `WorkflowBundle`, the registrar of a workflow's
//! services, the reader of the
//! `#[AsWorkflow]` classes, and the run-time
//! constructors of the workflow classes a container builds
//! ([`services`]).
//!
//! Upstream: none

pub mod attribute_reader;
mod definition_builder_object;
pub mod event_object;
pub(crate) mod exception_object;
#[cfg(feature = "security")]
mod guard_services;
pub mod services;
pub mod workflow_attribute_pass;
pub mod workflow_debug_pass;
pub mod workflow_guard_listener_pass;
pub mod workflow_object;
pub mod workflow_service_registrar;
pub mod workflow_services;
pub mod workflow_validator_pass;

pub use attribute_reader::AttributeReader;
pub use workflow_attribute_pass::WorkflowAttributePass;
pub use workflow_debug_pass::WorkflowDebugPass;
pub use workflow_guard_listener_pass::WorkflowGuardListenerPass;
pub use workflow_service_registrar::WorkflowServiceRegistrar;
pub use workflow_validator_pass::WorkflowValidatorPass;

/// `Symfony\Component\DependencyInjection\Compiler\CompilerPassInterface`.
pub(crate) const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";
