//! Port of Symfony\Component\Workflow\Registry.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Registry.php

use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::Object;
use php2rs_compatibility_tools::value::value::debug_class_name;

use crate::exception::{Error, Result};
use crate::support_strategy::WorkflowSupportStrategyInterface;
use crate::workflow_interface::WorkflowInterface;

type Entry = (
    Arc<dyn WorkflowInterface>,
    Arc<dyn WorkflowSupportStrategyInterface>,
);

#[derive(Default)]
pub struct Registry {
    workflows: RwLock<Vec<Entry>>,
}

impl Registry {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Registry";

    pub fn new() -> Self {
        Self::default()
    }

    fn entries(&self) -> Vec<Entry> {
        self.workflows
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `addWorkflow($workflow, $supportStrategy)`.
    pub fn add_workflow(
        &self,
        workflow: Arc<dyn WorkflowInterface>,
        support_strategy: Arc<dyn WorkflowSupportStrategyInterface>,
    ) {
        self.workflows
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .push((workflow, support_strategy));
    }

    /// `has($subject, $workflowName)`.
    pub fn has(&self, subject: &Object, workflow_name: Option<&str>) -> Result<bool> {
        for (workflow, strategy) in self.entries() {
            if Self::supports(&workflow, &strategy, subject, workflow_name)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `get($subject, $workflowName)`.
    pub fn get(
        &self,
        subject: &Object,
        workflow_name: Option<&str>,
    ) -> Result<Arc<dyn WorkflowInterface>> {
        let mut matched = Vec::new();
        for (workflow, strategy) in self.entries() {
            if Self::supports(&workflow, &strategy, subject, workflow_name)? {
                matched.push(workflow);
            }
        }
        let subject_type = debug_class_name(subject.class());
        if matched.len() >= 2 {
            let names: Vec<&str> = matched.iter().map(|w| w.get_name()).collect();
            return Err(Error::invalid_argument(format!(
                "Too many workflows ({}) match this subject ({subject_type}); set a different name on each and use the second (name) argument of this method.",
                names.join(", ")
            )));
        }
        matched.pop().ok_or_else(|| {
            Error::invalid_argument(format!(
                "Unable to find a workflow for class \"{subject_type}\"."
            ))
        })
    }

    /// `all($subject)`.
    pub fn all(&self, subject: &Object) -> Result<Vec<Arc<dyn WorkflowInterface>>> {
        let mut matched = Vec::new();
        for (workflow, strategy) in self.entries() {
            if strategy.supports(&workflow, subject)? {
                matched.push(workflow);
            }
        }
        Ok(matched)
    }

    fn supports(
        workflow: &Arc<dyn WorkflowInterface>,
        strategy: &Arc<dyn WorkflowSupportStrategyInterface>,
        subject: &Object,
        workflow_name: Option<&str>,
    ) -> Result<bool> {
        if workflow_name.is_some_and(|name| name != workflow.get_name()) {
            return Ok(false);
        }
        strategy.supports(workflow, subject)
    }
}
