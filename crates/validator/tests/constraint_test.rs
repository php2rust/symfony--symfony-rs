//! Port of ConstraintTest.php.
//!
//! Upstream: symfony/validator Tests/ConstraintTest.php

use php_value::Value;
use symfony_validator::constraint::{Constraint, Target, Targets, get_error_name};
use symfony_validator::exception::Class;

use crate::fixtures::{ClassConstraint, ConstraintA};

#[test]
fn testAddDefaultGroupAddsGroup() {
    let constraint = ConstraintA::new(Value::Null, Value::Null, Some(vec!["Default".to_owned()]));
    constraint.add_implicit_group_name("Foo");
    assert_eq!(constraint.base.groups(), ["Default", "Foo"]);
}

#[test]
fn testGetTargetsCanBeString() {
    let constraint = ClassConstraint::default();
    assert_eq!(constraint.get_targets(), Targets::One(Target::Class));
    assert_eq!(Target::Class.as_str(), "class");
}

#[test]
fn testGetTargetsCanBeArray() {
    let constraint = ConstraintA::new(Value::Null, Value::Null, None);
    assert_eq!(
        constraint.get_targets(),
        Targets::List(vec![Target::Property, Target::Class])
    );
}

#[test]
fn testGetErrorNameForUnknownCode() {
    // Constraint::getErrorName(1): `Constraint` has no error names.
    let error = get_error_name("Symfony\\Component\\Validator\\Constraint", &[], "1").unwrap_err();
    assert_eq!(error.class, Class::InvalidArgument);
}
