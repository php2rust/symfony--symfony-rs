//! The `SupportStrategy` namespace of symfony/workflow.
//!
//! Upstream: none

pub mod instance_of_support_strategy;
pub mod workflow_support_strategy_interface;

pub use instance_of_support_strategy::InstanceOfSupportStrategy;
pub use workflow_support_strategy_interface::WorkflowSupportStrategyInterface;
