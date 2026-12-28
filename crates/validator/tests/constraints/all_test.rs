//! Port of AllTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/AllTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::all::All;
use php2rs_rustfony_validator::constraints::composite::Nested;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::exception::{Class, Error};

use crate::common::shared;

#[test]
fn testRejectNonConstraints() {
    let result = All::new(vec![Nested::Value(Value::from("foo"))], Common::default());

    assert!(matches!(
        result,
        Err(Error {
            class: Class::ConstraintDefinition,
            ..
        })
    ));
}

#[test]
fn testRejectValidConstraint() {
    let result = All::new(
        vec![Nested::Constraint(shared(Valid::default()))],
        Common::default(),
    );

    assert!(matches!(
        result,
        Err(Error {
            class: Class::ConstraintDefinition,
            ref message,
            ..
        }) if message.contains("The constraint Valid cannot be nested inside constraint \"Symfony\\Component\\Validator\\Constraints\\All\". You can only declare the Valid constraint directly on a field or method or within the Sequentially constraint.")
    ));
}

/// `new All(null)` and `new All([])`: both are an empty list here.
fn assert_missing_constraints() {
    let Err(error) = All::new(Vec::new(), Common::default()) else {
        panic!("expected MissingOptionsException");
    };

    assert!(matches!(error.class, Class::MissingOptions(_)));
    assert_eq!(
        error.message,
        format!(
            "The options \"constraints\" must be set for constraint \"{}\".",
            All::CLASS
        )
    );
}

#[test]
fn testMissingConstraints() {
    assert_missing_constraints();
}

#[test]
fn testMissingConstraintsDoctrineStyle() {
    assert_missing_constraints();
}
