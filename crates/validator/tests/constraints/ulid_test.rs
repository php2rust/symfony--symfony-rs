//! Port of UlidTest.php. testAttributes waits for the `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/UlidTest.php

use symfony_validator::constraints::ulid::{Ulid, UlidOptions};
use symfony_validator::exception::Class;

#[test]
fn testUnexpectedValidationFormat() {
    let Err(error) = Ulid::new(UlidOptions {
        format: Some("invalid".to_owned()),
        ..UlidOptions::default()
    }) else {
        panic!("expected a ConstraintDefinitionException");
    };
    assert!(matches!(error.class, Class::ConstraintDefinition));
    assert_eq!(
        error.message,
        "The \"invalid\" validation format is not supported."
    );
}
