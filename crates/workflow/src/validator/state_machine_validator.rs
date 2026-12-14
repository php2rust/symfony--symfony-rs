//! Port of Symfony\Component\Workflow\Validator\StateMachineValidator.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow Validator/StateMachineValidator.php

use std::collections::HashSet;

use crate::definition::Definition;
use crate::exception::{Error, Result};
use crate::validator::definition_validator_interface::DefinitionValidatorInterface;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StateMachineValidator;

impl StateMachineValidator {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\Validator\\StateMachineValidator";
}

impl DefinitionValidatorInterface for StateMachineValidator {
    fn validate(&self, definition: &Definition, name: &str) -> Result<()> {
        let mut transition_from_names: HashSet<(String, String)> = HashSet::new();
        for transition in definition.get_transitions() {
            let tos = transition.tos();
            // Make sure that each transition has exactly one TO.
            if tos.len() != 1 {
                return Err(Error::invalid_definition(format!(
                    "A transition in StateMachine can only have one output. But the transition \"{}\" in StateMachine \"{name}\" has {} outputs.",
                    transition.get_name(),
                    tos.len()
                )));
            }
            for arc in transition.froms() {
                if arc.weight > 1 {
                    return Err(Error::invalid_definition(format!(
                        "A transition in StateMachine can only have arc with weight equals to one. But the transition \"{}\" in StateMachine \"{name}\" has an arc from \"{}\" to the transition with a weight equals to {}.",
                        transition.get_name(),
                        arc.place,
                        arc.weight
                    )));
                }
            }
            // Make sure that each transition has exactly one FROM.
            let froms = transition.froms();
            if froms.len() != 1 {
                return Err(Error::invalid_definition(format!(
                    "A transition in StateMachine can only have one input. But the transition \"{}\" in StateMachine \"{name}\" has {} inputs.",
                    transition.get_name(),
                    froms.len()
                )));
            }
            for arc in tos {
                if arc.weight != 1 {
                    return Err(Error::invalid_definition(format!(
                        "A transition in StateMachine can only have arc with weight equals to one. But the transition \"{}\" in StateMachine \"{name}\" has an arc from the transition to \"{}\" with a weight equals to {}.",
                        transition.get_name(),
                        arc.place,
                        arc.weight
                    )));
                }
            }
            // Enforcing uniqueness of the names of transitions starting at
            // each node.
            let from = froms[0].place.clone();
            if !transition_from_names.insert((from.clone(), transition.get_name().to_owned())) {
                return Err(Error::invalid_definition(format!(
                    "A transition from a place/state must have an unique name. Multiple transitions named \"{}\" from place/state \"{from}\" were found on StateMachine \"{name}\".",
                    transition.get_name()
                )));
            }
        }
        let initial_places = definition.get_initial_places();
        if initial_places.len() >= 2 {
            return Err(Error::invalid_definition(format!(
                "The state machine \"{name}\" cannot store many places. But the definition has {} initial places. Only one is supported.",
                initial_places.len()
            )));
        }
        Ok(())
    }
}
