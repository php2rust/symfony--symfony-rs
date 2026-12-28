//! Port of SequentiallyTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/SequentiallyTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraint::{Constraint, ConstraintRef};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::composite::{Nested, list};
use php2rs_rustfony_validator::constraints::sequentially::Sequentially;
use php2rs_rustfony_validator::constraints::type_constraint::Type;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::serialization::{
    serialize_constraint, unserialize_constraint,
};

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

fn groups(names: &[&str]) -> Common {
    Common {
        groups: Some(names.iter().map(|name| (*name).to_owned()).collect()),
        ..Common::default()
    }
}

/// The groups of the nested `Valid` at `index`: `None` when never set.
fn valid_groups(constraint: &Sequentially, index: usize) -> Option<Vec<String>> {
    match constraint.constraints[index].downcast_ref::<Valid>() {
        Some(valid) => valid.groups(),
        None => panic!("expected a Valid constraint"),
    }
}

#[test]
fn testAcceptValidConstraint() -> Result<(), Error> {
    let valid: ConstraintRef = Arc::new(Valid::default());

    let constraint = Sequentially::new(list([valid.clone()]), Common::default())?;

    assert_eq!(constraint.constraints.len(), 1);
    assert!(Arc::ptr_eq(&constraint.constraints[0], &valid));
    assert_eq!(constraint.base.groups(), ["Default"]);
    assert_eq!(valid_groups(&constraint, 0), None);
    Ok(())
}

#[test]
fn testValidWithoutGroupsDoesNotInheritExplicitGroups() -> Result<(), Error> {
    let r#type: ConstraintRef =
        Arc::new(Type::new(Some("object".into()), None, Common::default())?);

    let constraint = Sequentially::new(
        list([r#type, Arc::new(Valid::default())]),
        groups(&["custom"]),
    )?;

    assert_eq!(constraint.base.groups(), ["custom"]);
    assert_eq!(constraint.constraints[0].groups(), ["custom"]);
    assert_eq!(valid_groups(&constraint, 1), None);
    Ok(())
}

const GROUPS_ERROR: &str = "The constraint Valid cannot define groups when nested inside constraint \"Symfony\\Component\\Validator\\Constraints\\Sequentially\". Set the groups on the Sequentially constraint instead.";

#[test]
fn testRejectValidWithExplicitGroups() {
    assert_error(
        Sequentially::new(
            vec![Nested::Constraint(Arc::new(Valid::new(
                groups(&["custom"]),
                None,
            )))],
            Common::default(),
        ),
        |class| matches!(class, Class::ConstraintDefinition),
        GROUPS_ERROR,
    );
}

#[test]
fn testRejectValidWithExplicitTriggerGroups() {
    assert_error(
        Sequentially::new(
            vec![Nested::Constraint(Arc::new(
                Valid::new(groups(&["trigger"]), None).with_restrict_groups(false),
            ))],
            groups(&["trigger"]),
        ),
        |class| matches!(class, Class::ConstraintDefinition),
        GROUPS_ERROR,
    );
}

#[test]
fn testAcceptValidWithoutGroupsAndUnrestrictedCascading() -> Result<(), Error> {
    let constraint = Sequentially::new(
        vec![Nested::Constraint(Arc::new(
            Valid::default().with_restrict_groups(false),
        ))],
        groups(&["custom"]),
    )?;

    assert_eq!(constraint.base.groups(), ["custom"]);
    assert_eq!(valid_groups(&constraint, 0), None);
    Ok(())
}

#[test]
fn testImplicitGroupNameIsNotForwardedToValidWithoutGroups() -> Result<(), Error> {
    let constraint = Sequentially::new(
        vec![Nested::Constraint(Arc::new(Valid::default()))],
        Common::default(),
    )?;

    constraint.add_implicit_group_name("ImplicitGroup");

    assert_eq!(constraint.base.groups(), ["Default", "ImplicitGroup"]);
    assert_eq!(valid_groups(&constraint, 0), None);
    Ok(())
}

#[test]
fn testSerializationPreservesValidWithoutGroups() -> Result<(), Error> {
    let constraint: ConstraintRef = Arc::new(Sequentially::new(
        vec![Nested::Constraint(Arc::new(Valid::default()))],
        groups(&["custom"]),
    )?);

    let constraint = unserialize_constraint(serialize_constraint(&constraint)?.as_bytes())?;

    let Some(constraint) = constraint.downcast_ref::<Sequentially>() else {
        panic!("expected a Sequentially constraint");
    };
    assert_eq!(constraint.base.groups(), ["custom"]);
    assert_eq!(valid_groups(constraint, 0), None);
    Ok(())
}

#[test]
fn testValidInSequentiallyCannotBeAppliedAtClassLevel() -> Result<(), Error> {
    let mut metadata = ClassMetadata::new("stdClass");
    let constraint = Sequentially::new(
        vec![Nested::Constraint(Arc::new(Valid::default()))],
        Common::default(),
    )?;

    let Err(error) = metadata.add_constraint(Arc::new(constraint)) else {
        panic!("expected a ConstraintDefinitionException");
    };
    assert_eq!(error.class, Class::ConstraintDefinition);
    assert!(
        error.message.contains(
            "The constraint \"Symfony\\Component\\Validator\\Constraints\\Valid\" cannot be put on classes."
        ),
        "{}",
        error.message
    );
    Ok(())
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
