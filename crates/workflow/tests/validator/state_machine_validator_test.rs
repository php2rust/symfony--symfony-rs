//! Port of Tests/Validator/StateMachineValidatorTest.php.
//!
//! Upstream: symfony/workflow Tests/Validator/StateMachineValidatorTest.php

use php2rs_rustfony_workflow::InitialPlaces;
use php2rs_rustfony_workflow::validator::StateMachineValidator;

use super::{assert_invalid_containing, invalid, t, validate, weighted};

#[test]
fn testWithMultipleTransitionWithSameNameShareInput() {
    let transitions = vec![t("t1", &["a"], &["b"]), t("t1", &["a"], &["c"])];
    assert_invalid_containing(
        validate(
            &StateMachineValidator,
            &["a", "b", "c"],
            transitions,
            InitialPlaces::None,
        ),
        "A transition from a place/state must have an unique name.",
    );
}

#[test]
fn testWithMultipleTos() {
    let transitions = vec![t("t1", &["a"], &["b", "c"])];
    assert_invalid_containing(
        validate(
            &StateMachineValidator,
            &["a", "b", "c"],
            transitions,
            InitialPlaces::None,
        ),
        "A transition in StateMachine can only have one output.",
    );
}

#[test]
fn testWithMultipleFroms() {
    let transitions = vec![t("t1", &["a", "b"], &["c"])];
    assert_invalid_containing(
        validate(
            &StateMachineValidator,
            &["a", "b", "c"],
            transitions,
            InitialPlaces::None,
        ),
        "A transition in StateMachine can only have one input.",
    );
}

#[test]
fn testValid() {
    let transitions = vec![t("t1", &["a"], &["b"]), t("t2", &["a"], &["c"])];
    assert_eq!(
        validate(
            &StateMachineValidator,
            &["a", "b", "c"],
            transitions,
            InitialPlaces::None
        ),
        Ok(())
    );
}

#[test]
fn testWithTooManyInitialPlaces() {
    assert_eq!(
        validate(
            &StateMachineValidator,
            &["a", "b", "c"],
            vec![],
            vec!["a", "b"]
        ),
        invalid(
            "The state machine \"foo\" cannot store many places. But the definition has 2 initial places. Only one is supported."
        )
    );
}

#[test]
fn testWithArcInFromTooHeavy() {
    let transitions = vec![weighted("t1", ("a", 2), ("b", 1))];
    assert_eq!(
        validate(
            &StateMachineValidator,
            &["a", "b"],
            transitions,
            InitialPlaces::None
        ),
        invalid(
            "A transition in StateMachine can only have arc with weight equals to one. But the transition \"t1\" in StateMachine \"foo\" has an arc from \"a\" to the transition with a weight equals to 2."
        )
    );
}

#[test]
fn testWithArcInToTooHeavy() {
    let transitions = vec![weighted("t1", ("a", 1), ("b", 2))];
    assert_eq!(
        validate(
            &StateMachineValidator,
            &["a", "b"],
            transitions,
            InitialPlaces::None
        ),
        invalid(
            "A transition in StateMachine can only have arc with weight equals to one. But the transition \"t1\" in StateMachine \"foo\" has an arc from the transition to \"b\" with a weight equals to 2."
        )
    );
}
