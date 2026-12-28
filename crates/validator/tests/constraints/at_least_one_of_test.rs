//! Port of AtLeastOneOfTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/AtLeastOneOfTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::at_least_one_of::{AtLeastOneOf, AtLeastOneOfOptions};
use php2rs_rustfony_validator::constraints::composite::Nested;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::exception::{Class, Error};

fn assert_error(result: Result<AtLeastOneOf, Error>, class: fn(&Class) -> bool, message: &str) {
    let Err(error) = result else {
        panic!("expected an exception");
    };
    assert!(class(&error.class), "{:?}", error.class);
    assert!(error.message.contains(message), "{}", error.message);
}

#[test]
fn testRejectNonConstraints() {
    assert_error(
        AtLeastOneOf::new(
            vec![Nested::Value(Value::from("foo"))],
            AtLeastOneOfOptions::default(),
        ),
        |class| matches!(class, Class::ConstraintDefinition),
        "",
    );
}

#[test]
fn testRejectValidConstraint() {
    assert_error(
        AtLeastOneOf::new(
            vec![Nested::Constraint(Arc::new(Valid::default()))],
            AtLeastOneOfOptions::default(),
        ),
        |class| matches!(class, Class::ConstraintDefinition),
        "",
    );
}

#[test]
fn testMissingConstraints() {
    assert_error(
        AtLeastOneOf::new(Vec::new(), AtLeastOneOfOptions::default()),
        |class| matches!(class, Class::MissingOptions(_)),
        "The options \"constraints\" must be set for constraint \"Symfony\\Component\\Validator\\Constraints\\AtLeastOneOf\".",
    );
}

/// `new AtLeastOneOf([])`: the same as no constraints in Rust.
#[test]
fn testMissingConstraintsDoctrineStyle() {
    assert_error(
        AtLeastOneOf::new(Vec::new(), AtLeastOneOfOptions::default()),
        |class| matches!(class, Class::MissingOptions(_)),
        "The options \"constraints\" must be set for constraint \"Symfony\\Component\\Validator\\Constraints\\AtLeastOneOf\".",
    );
}
