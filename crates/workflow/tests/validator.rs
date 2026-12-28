//! The `Tests/Validator` directory.
//!
//! Upstream: none

mod state_machine_validator_test;
mod workflow_validator_test;

use std::sync::Arc;

use php2rs_rustfony_workflow::validator::DefinitionValidatorInterface;
use php2rs_rustfony_workflow::{Arc as WfArc, Definition, InitialPlaces, Transition};

const INVALID_DEFINITION: &str =
    "Symfony\\Component\\Workflow\\Exception\\InvalidDefinitionException";

/// `$validator->validate(new Definition($places, $transitions,
/// $initialPlaces), 'foo')`: `Ok` or the exception's class and message.
fn validate(
    validator: &dyn DefinitionValidatorInterface,
    places: &[&str],
    transitions: Vec<Transition>,
    initial_places: impl Into<InitialPlaces>,
) -> Result<(), (String, String)> {
    let definition = Definition::new(
        places,
        transitions.into_iter().map(Arc::new),
        initial_places,
        None,
    )
    .unwrap();
    validator
        .validate(&definition, "foo")
        .map_err(|e| (e.class_name().to_owned(), e.message().to_owned()))
}

/// The `InvalidDefinitionException` with this message.
fn invalid(message: &str) -> Result<(), (String, String)> {
    Err((INVALID_DEFINITION.to_owned(), message.to_owned()))
}

fn t(name: &str, from: &[&str], to: &[&str]) -> Transition {
    Transition::new(name, from.iter().copied(), to.iter().copied()).unwrap()
}

/// `new Transition($name, [new Arc($from, $w1)], [new Arc($to, $w2)])`.
fn weighted(name: &str, from: (&str, i64), to: (&str, i64)) -> Transition {
    Transition::new(
        name,
        [WfArc::new(from.0, from.1).unwrap()],
        [WfArc::new(to.0, to.1).unwrap()],
    )
    .unwrap()
}

/// `expectException(InvalidDefinitionException::class)` and
/// `expectExceptionMessage($part)`: PHPUnit checks that the message
/// contains the text.
fn assert_invalid_containing(result: Result<(), (String, String)>, part: &str) {
    let (class, message) = result.unwrap_err();
    assert_eq!(
        (class.as_str(), message.contains(part)),
        (INVALID_DEFINITION, true),
        "message: {message}"
    );
}
