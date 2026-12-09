//! Port of SequentiallyTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/SequentiallyTest.php

use std::sync::Arc;

use php_value::Value;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::composite::Nested;
use symfony_validator::constraints::sequentially::Sequentially;
use symfony_validator::constraints::valid::Valid;
use symfony_validator::exception::{Class, Error};

fn assert_error(result: Result<Sequentially, Error>, class: fn(&Class) -> bool, message: &str) {
    let Err(error) = result else {
        panic!("expected an exception");
    };
    assert!(class(&error.class), "{:?}", error.class);
    assert!(error.message.contains(message), "{}", error.message);
}

#[test]
fn testRejectNonConstraints() {
    assert_error(
        Sequentially::new(vec![Nested::Value(Value::from("foo"))], Common::default()),
        |class| matches!(class, Class::ConstraintDefinition),
        "The value \"foo\" is not an instance of Constraint in constraint \"Symfony\\Component\\Validator\\Constraints\\Sequentially\"",
    );
}

#[test]
fn testRejectValidConstraint() {
    assert_error(
        Sequentially::new(
            vec![Nested::Constraint(Arc::new(Valid::default()))],
            Common::default(),
        ),
        |class| matches!(class, Class::ConstraintDefinition),
        "The constraint Valid cannot be nested inside constraint \"Symfony\\Component\\Validator\\Constraints\\Sequentially\"",
    );
}

#[test]
fn testMissingConstraints() {
    assert_error(
        Sequentially::new(Vec::new(), Common::default()),
        |class| matches!(class, Class::MissingOptions(_)),
        "The options \"constraints\" must be set for constraint \"Symfony\\Component\\Validator\\Constraints\\Sequentially\".",
    );
}

/// `new Sequentially([])`: the same as no constraints in Rust.
#[test]
fn testMissingConstraintsDoctrineStyle() {
    assert_error(
        Sequentially::new(Vec::new(), Common::default()),
        |class| matches!(class, Class::MissingOptions(_)),
        "The options \"constraints\" must be set for constraint \"Symfony\\Component\\Validator\\Constraints\\Sequentially\".",
    );
}
