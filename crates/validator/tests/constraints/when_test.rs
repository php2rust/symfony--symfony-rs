//! Port of WhenTest.php. `testAttributes` waits for the
//! `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/WhenTest.php

use symfony_validator::constraints::composite::Nested;
use symfony_validator::constraints::when::{When, WhenOptions};
use symfony_validator::exception::{Class, Error};

fn error(result: Result<When, Error>) -> Option<Error> {
    result.err()
}

#[test]
fn testMissingConstraints() {
    let error = error(When::new("true", None, WhenOptions::default()));
    assert!(matches!(
        error.as_ref().map(|error| &error.class),
        Some(Class::MissingOptions(_))
    ));
    assert_eq!(
        error.map(|error| error.message),
        Some(
            "The options \"constraints\" must be set for constraint \"Symfony\\Component\\Validator\\Constraints\\When\"."
                .to_owned()
        )
    );
}

#[test]
fn testNonConstraintsAreRejected() {
    let error = error(When::new(
        "true",
        Some(vec![Nested::Value(php_value::Value::from("foo"))]),
        WhenOptions::default(),
    ));
    assert!(matches!(
        error.as_ref().map(|error| &error.class),
        Some(Class::ConstraintDefinition)
    ));
    assert!(error.is_some_and(|error| error.message.starts_with(
        "The value \"foo\" is not an instance of Constraint in constraint \"Symfony\\Component\\Validator\\Constraints\\When\""
    )));
}
