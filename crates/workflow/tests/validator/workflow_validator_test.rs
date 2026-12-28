//! Port of Tests/Validator/WorkflowValidatorTest.php.
//!
//! Upstream: symfony/workflow Tests/Validator/WorkflowValidatorTest.php

use php2rs_rustfony_workflow::InitialPlaces;
use php2rs_rustfony_workflow::validator::WorkflowValidator;

use super::{invalid, t, validate, weighted};

#[test]
fn testWorkflowWithInvalidNames() {
    let transitions = vec![
        t("t0", &["c"], &["b"]),
        t("t1", &["a"], &["b"]),
        t("t1", &["a"], &["c"]),
    ];
    assert_eq!(
        validate(
            &WorkflowValidator::new(false),
            &["a", "b", "c"],
            transitions,
            InitialPlaces::None
        ),
        invalid(
            "All transitions for a place must have an unique name. Multiple transitions named \"t1\" where found for place \"a\" in workflow \"foo\"."
        )
    );
}

#[test]
fn testSameTransitionNameButNotSamePlace() {
    let transitions = vec![
        t("t1", &["a"], &["b"]),
        t("t1", &["b"], &["c"]),
        t("t1", &["d"], &["c"]),
    ];
    assert_eq!(
        validate(
            &WorkflowValidator::new(false),
            &["a", "b", "c", "d"],
            transitions,
            InitialPlaces::None
        ),
        Ok(())
    );
}

#[test]
fn testWithTooManyOutput() {
    let transitions = vec![t("t1", &["a"], &["b", "c"])];
    assert_eq!(
        validate(
            &WorkflowValidator::new(true),
            &["a", "b", "c"],
            transitions,
            InitialPlaces::None
        ),
        invalid(
            "The marking store of workflow \"foo\" cannot store many places. But the transition \"t1\" has too many output (2). Only one is accepted."
        )
    );
}

#[test]
fn testWithTooManyInitialPlaces() {
    let transitions = vec![t("t1", &["a"], &["b"])];
    assert_eq!(
        validate(
            &WorkflowValidator::new(true),
            &["a", "b", "c"],
            transitions,
            vec!["a", "b"]
        ),
        invalid(
            "The marking store of workflow \"foo\" cannot store many places. But the definition has 2 initial places. Only one is supported."
        )
    );
}

#[test]
fn testWithArcInFromTooHeavy() {
    let transitions = vec![weighted("t1", ("a", 2), ("b", 1))];
    assert_eq!(
        validate(
            &WorkflowValidator::new(true),
            &["a", "b"],
            transitions,
            InitialPlaces::None
        ),
        invalid(
            "The marking store of workflow \"foo\" cannot store many places. But the transition \"t1\" has an arc from place \"a\" with a weight of 2."
        )
    );
}

#[test]
fn testWithArcInToTooHeavy() {
    let transitions = vec![weighted("t1", ("a", 1), ("b", 2))];
    assert_eq!(
        validate(
            &WorkflowValidator::new(true),
            &["a", "b"],
            transitions,
            InitialPlaces::None
        ),
        invalid(
            "The marking store of workflow \"foo\" cannot store many places. But the transition \"t1\" has an arc to place \"b\" with a weight of 2."
        )
    );
}
