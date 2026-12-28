//! Port of Symfony\Component\Workflow\SupportStrategy\WorkflowSupportStrategyInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow SupportStrategy/WorkflowSupportStrategyInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;

use crate::exception::Result;
use crate::workflow_interface::WorkflowInterface;

pub trait WorkflowSupportStrategyInterface: Send + Sync {
    /// `supports($workflow, $subject)`.
    fn supports(&self, workflow: &Arc<dyn WorkflowInterface>, subject: &Object) -> Result<bool>;
}

/// A closure is a strategy (a test stub's `willReturnCallback()`).
impl<F> WorkflowSupportStrategyInterface for F
where
    F: Fn(&Arc<dyn WorkflowInterface>, &Object) -> bool + Send + Sync,
{
    fn supports(&self, workflow: &Arc<dyn WorkflowInterface>, subject: &Object) -> Result<bool> {
        Ok(self(workflow, subject))
    }
}
