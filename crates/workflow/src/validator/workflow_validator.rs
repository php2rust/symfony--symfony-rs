//! Port of Symfony\Component\Workflow\Validator\WorkflowValidator.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Validator/WorkflowValidator.php

use std::collections::HashMap;

use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::validator::definition_validator_interface::DefinitionValidatorInterface;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkflowValidator {
    single_place: bool,
}

impl WorkflowValidator {
    pub const CLASS: &'static str = "Symfony\\Component\\Workflow\\Validator\\WorkflowValidator";

    /// `new WorkflowValidator($singlePlace)`.
    pub fn new(single_place: bool) -> Self {
        Self { single_place }
    }
}

impl DefinitionValidatorInterface for WorkflowValidator {
    fn validate(&self, definition: &Definition, name: &str) -> Result<()> {
        // Make sure all transitions for one place has unique name.
        let mut places: HashMap<&str, Vec<&str>> = HashMap::new();
        for transition in definition.get_transitions() {
            for arc in transition.froms() {
                let names = places.entry(arc.place.as_str()).or_default();
                if names.contains(&transition.get_name()) {
                    return Err(Error::invalid_definition(format!(
                        "All transitions for a place must have an unique name. Multiple transitions named \"{}\" where found for place \"{}\" in workflow \"{name}\".",
                        transition.get_name(),
                        arc.place
                    )));
                }
                names.push(transition.get_name());
            }
        }
        if !self.single_place {
            return Ok(());
        }
        for transition in definition.get_transitions() {
            let tos = transition.tos();
            if tos.len() > 1 {
                return Err(Error::invalid_definition(format!(
                    "The marking store of workflow \"{name}\" cannot store many places. But the transition \"{}\" has too many output ({}). Only one is accepted.",
                    transition.get_name(),
                    tos.len()
                )));
            }
            for arc in transition.froms() {
                if arc.weight > 1 {
                    return Err(Error::invalid_definition(format!(
                        "The marking store of workflow \"{name}\" cannot store many places. But the transition \"{}\" has an arc from place \"{}\" with a weight of {}.",
                        transition.get_name(),
                        arc.place,
                        arc.weight
                    )));
                }
            }
            for arc in tos {
                if arc.weight > 1 {
                    return Err(Error::invalid_definition(format!(
                        "The marking store of workflow \"{name}\" cannot store many places. But the transition \"{}\" has an arc to place \"{}\" with a weight of {}.",
                        transition.get_name(),
                        arc.place,
                        arc.weight
                    )));
                }
            }
        }
        let initial_places = definition.get_initial_places();
        if initial_places.len() >= 2 {
            return Err(Error::invalid_definition(format!(
                "The marking store of workflow \"{name}\" cannot store many places. But the definition has {} initial places. Only one is supported.",
                initial_places.len()
            )));
        }
        Ok(())
    }
}
