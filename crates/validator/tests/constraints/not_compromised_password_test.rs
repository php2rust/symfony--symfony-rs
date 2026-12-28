//! Port of NotCompromisedPasswordTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NotCompromisedPasswordTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::not_compromised_password::NotCompromisedPassword;

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

#[test]
fn testDefaultValues() {
    let constraint = NotCompromisedPassword::default_constraint();
    assert_eq!(constraint.threshold, 1);
    assert!(!constraint.skip_on_error);
}

#[test]
fn testAttributes() {
    let metadata = load_attributes("NotCompromisedPasswordDummy");

    let a: NotCompromisedPassword = property_constraint(&metadata, "a");
    assert_eq!(a.threshold, 1);
    assert!(!a.skip_on_error);

    let b: NotCompromisedPassword = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.threshold, 42);
    assert!(b.skip_on_error);
    assert_eq!(
        b.base.groups(),
        default_groups("NotCompromisedPasswordDummy")
    );

    let c: NotCompromisedPassword = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
    assert_ne!(c.base.payload, Value::Null);
}
