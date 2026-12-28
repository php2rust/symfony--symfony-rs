//! Port of UlidTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/UlidTest.php

use php2rs_rustfony_validator::constraints::ulid::{Ulid, UlidOptions};
use php2rs_rustfony_validator::exception::Class;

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

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("UlidDummy");

    let b: Ulid = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("UlidDummy"));
    assert_eq!(b.format, Ulid::FORMAT_BASE_58);

    let c: Ulid = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
