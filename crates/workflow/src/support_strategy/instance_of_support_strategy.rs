//! Port of Symfony\Component\Workflow\SupportStrategy\InstanceOfSupportStrategy.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow SupportStrategy/InstanceOfSupportStrategy.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;
use php2rs_compatibility_tools::value::object::is_instance;

use crate::exception::Result;
use crate::support_strategy::workflow_support_strategy_interface::WorkflowSupportStrategyInterface;
use crate::workflow_interface::WorkflowInterface;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceOfSupportStrategy {
    class_name: String,
}

impl InstanceOfSupportStrategy {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\SupportStrategy\\InstanceOfSupportStrategy";

    pub fn new(class_name: impl Into<String>) -> Self {
        Self {
            class_name: class_name.into(),
        }
    }

    /// `getClassName()`.
    pub fn get_class_name(&self) -> &str {
        &self.class_name
    }
}

impl WorkflowSupportStrategyInterface for InstanceOfSupportStrategy {
    fn supports(&self, _workflow: &Arc<dyn WorkflowInterface>, subject: &Object) -> Result<bool> {
        Ok(is_instance(subject.as_ref(), &self.class_name))
    }
}
