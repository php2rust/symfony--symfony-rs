//! Port of ExpressionTest.php. `testAttributes` waits for the
//! `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/ExpressionTest.php

use symfony_validator::constraints::expression::{Expression, ExpressionOptions};
use symfony_validator::exception::Class;

#[test]
fn testMissingPattern() {
    let error = Expression::new(ExpressionOptions::default()).err();
    assert!(matches!(
        error.as_ref().map(|error| &error.class),
        Some(Class::MissingOptions(options)) if options == &["expression".to_owned()]
    ));
    assert_eq!(
        error.map(|error| error.message),
        Some(format!(
            "The options \"expression\" must be set for constraint \"{}\".",
            Expression::CLASS
        ))
    );
}
