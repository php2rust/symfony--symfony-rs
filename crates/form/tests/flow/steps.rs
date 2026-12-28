//! Step builders for the tests of the steps.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::form_type;
use php2rs_rustfony_form::flow::step_flow_builder::{StepFlowBuilder, StepRef};

/// `new StepFlowBuilder($name)`.
pub fn builder(name: &str) -> StepRef {
    StepFlowBuilder::new(name, form_type::CLASS, PhpArray::new())
}

/// `$step->addStep($name)` for each name.
pub fn add(step: &StepRef, names: &[&str]) -> Result<(), Error> {
    for name in names {
        step.add_step(name, None, PhpArray::new(), None, 0)?;
    }
    Ok(())
}

/// `[$step->getName() => $step->getStepConfig(), ...]`.
pub fn config(steps: &[StepRef]) -> Result<Vec<(String, StepRef)>, Error> {
    steps
        .iter()
        .map(|step| Ok((step.get_name().to_owned(), step.get_step_config()?)))
        .collect()
}
