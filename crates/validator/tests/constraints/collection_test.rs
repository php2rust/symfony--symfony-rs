//! Port of CollectionTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CollectionTest.php

use php2rs_compatibility_tools::value::Key;
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::collection::{Collection, CollectionOptions, Field};
use php2rs_rustfony_validator::constraints::composite::Nested;
use php2rs_rustfony_validator::constraints::email::{Email, EmailOptions};
use php2rs_rustfony_validator::constraints::existence::{Optional, Required};
use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::exception::{Class, Error};

use crate::common::{TestResult, shared};

fn key(name: &str) -> Key {
    Key::from(name)
}

fn valid() -> ConstraintRef {
    shared(Valid::default())
}

fn required(constraints: Vec<Nested>) -> Result<ConstraintRef, Error> {
    Ok(shared(Required::new(constraints, Common::default())?))
}

fn optional(constraints: Vec<Nested>) -> Result<ConstraintRef, Error> {
    Ok(shared(Optional::new(constraints, Common::default())?))
}

fn assert_definition_error<T>(result: &Result<T, Error>) {
    assert!(matches!(
        result,
        Err(Error {
            class: Class::ConstraintDefinition,
            ..
        })
    ));
}

/// `foo bar baz` as the extra fields message, extra fields allowed.
fn extra_fields_allowed() -> CollectionOptions {
    CollectionOptions {
        allow_extra_fields: Some(true),
        extra_fields_message: Some("foo bar baz".to_owned()),
        ..CollectionOptions::default()
    }
}

#[test]
fn testRejectValidConstraint() {
    assert_definition_error(&Collection::new(
        Some(vec![(key("foo"), Field::from(valid()))]),
        CollectionOptions::default(),
    ));
}

#[test]
fn testRejectValidConstraintWithinOptional() {
    assert_definition_error(&optional(vec![Nested::Constraint(valid())]));
}

#[test]
fn testRejectValidConstraintWithinRequired() {
    assert_definition_error(&required(vec![Nested::Constraint(valid())]));
}

#[test]
fn testConstraintHasDefaultGroupWithOptionalValues() -> TestResult {
    let constraint = Collection::new(
        Some(vec![
            (key("foo"), Field::from(required(Vec::new())?)),
            (key("bar"), Field::from(optional(Vec::new())?)),
        ]),
        CollectionOptions::default(),
    )?;

    assert_eq!(constraint.base.groups(), ["Default"]);
    assert_eq!(
        constraint.field(&key("foo")).map(|c| c.groups()),
        Some(vec!["Default".to_owned()])
    );
    assert_eq!(
        constraint.field(&key("bar")).map(|c| c.groups()),
        Some(vec!["Default".to_owned()])
    );
    Ok(())
}

#[test]
fn testAllKeysAreKnowOptions() -> TestResult {
    let constraint = Collection::new(
        Some(vec![
            (key("fields"), Field::from(vec![required(Vec::new())?])),
            (key("properties"), Field::from(vec![required(Vec::new())?])),
            (key("catalog"), Field::from(vec![optional(Vec::new())?])),
        ]),
        extra_fields_allowed(),
    )?;

    assert!(
        constraint
            .field(&key("fields"))
            .is_some_and(|c| c.downcast_ref::<Required>().is_some())
    );
    assert!(
        constraint
            .field(&key("properties"))
            .is_some_and(|c| c.downcast_ref::<Required>().is_some())
    );
    assert!(
        constraint
            .field(&key("catalog"))
            .is_some_and(|c| c.downcast_ref::<Optional>().is_some())
    );
    assert!(constraint.allow_extra_fields);
    assert_eq!(constraint.extra_fields_message, "foo bar baz");
    Ok(())
}

#[test]
fn testEmptyFields() -> TestResult {
    let constraint = Collection::new(
        Some(Vec::new()),
        CollectionOptions {
            common: Common {
                groups: Some(Vec::new()),
                ..Common::default()
            },
            ..extra_fields_allowed()
        },
    )?;

    assert!(constraint.allow_extra_fields);
    assert_eq!(constraint.extra_fields_message, "foo bar baz");
    Ok(())
}

#[test]
fn testEmptyFieldsInOptions() -> TestResult {
    let constraint = Collection::new(Some(Vec::new()), extra_fields_allowed())?;

    assert_eq!(constraint.fields.len(), 0);
    assert!(constraint.allow_extra_fields);
    assert_eq!(constraint.extra_fields_message, "foo bar baz");
    Ok(())
}

/// `[[]]` and `[null]` for the field.
fn empty_field_cases() -> [Field; 2] {
    [Field::List(Vec::new()), Field::Null]
}

fn assert_empty_constraint_list(field: Field) -> TestResult {
    let constraint = Collection::new(Some(vec![(key("foo"), field)]), extra_fields_allowed())?;

    assert!(
        constraint
            .field(&key("foo"))
            .is_some_and(|c| c.downcast_ref::<Required>().is_some())
    );
    assert!(constraint.allow_extra_fields);
    assert_eq!(constraint.extra_fields_message, "foo bar baz");
    Ok(())
}

#[test]
fn testEmptyConstraintListForField() -> TestResult {
    for field in empty_field_cases() {
        assert_empty_constraint_list(field)?;
    }
    Ok(())
}

#[test]
fn testEmptyConstraintListForFieldInOptions() -> TestResult {
    for field in empty_field_cases() {
        assert_empty_constraint_list(field)?;
    }
    Ok(())
}

#[test]
fn testMissingFields() {
    let Err(error) = Collection::new(None, CollectionOptions::default()) else {
        panic!("expected MissingOptionsException");
    };

    assert!(matches!(error.class, Class::MissingOptions(_)));
    assert_eq!(
        error.message,
        format!(
            "The options \"fields\" must be set for constraint \"{}\".",
            Collection::CLASS
        )
    );
}

fn email() -> Result<Nested, Error> {
    Ok(Nested::Constraint(shared(Email::new(
        EmailOptions::default(),
    )?)))
}

#[test]
fn testAcceptOptionalConstraintAsOneElementArray() -> TestResult {
    let collection1 = Collection::new(
        Some(vec![(
            key("alternate_email"),
            Field::from(vec![optional(vec![email()?])?]),
        )]),
        CollectionOptions::default(),
    )?;
    let collection2 = Collection::new(
        Some(vec![(
            key("alternate_email"),
            Field::from(optional(vec![email()?])?),
        )]),
        CollectionOptions::default(),
    )?;
    assert_eq!(collection1, collection2);
    Ok(())
}

#[test]
fn testAcceptRequiredConstraintAsOneElementArray() -> TestResult {
    let collection1 = Collection::new(
        Some(vec![(
            key("alternate_email"),
            Field::from(vec![required(vec![email()?])?]),
        )]),
        CollectionOptions::default(),
    )?;
    let collection2 = Collection::new(
        Some(vec![(
            key("alternate_email"),
            Field::from(required(vec![email()?])?),
        )]),
        CollectionOptions::default(),
    )?;
    assert_eq!(collection1, collection2);
    Ok(())
}

fn in_groups(groups: &[&str]) -> Common {
    Common {
        groups: Some(groups.iter().map(|g| (*g).to_owned()).collect()),
        ..Common::default()
    }
}

/// `$field->constraints` of a `Required` field.
fn constraints_of(field: &ConstraintRef) -> &[ConstraintRef] {
    field
        .downcast_ref::<Required>()
        .map_or(&[], |field| &field.constraints)
}

#[test]
fn testFieldConstraintsWithoutGroupsGetTheGroupsOfTheCollection() -> TestResult {
    let not_blank = || -> ConstraintRef { shared(NotBlank::new(NotBlankOptions::default())) };
    let length: ConstraintRef = shared(Length::new(LengthOptions {
        min: Some(2),
        ..LengthOptions::default()
    })?);
    let constraint = Collection::new(
        Some(vec![
            (key("foo"), Field::from(not_blank())),
            (key("bar"), Field::from(vec![not_blank(), length])),
            (key("baz"), Field::List(Vec::new())),
        ]),
        CollectionOptions {
            common: in_groups(&["my-group"]),
            ..CollectionOptions::default()
        },
    )?;

    assert_eq!(constraint.base.groups(), ["my-group"]);

    for ((_, field), count) in constraint.fields.iter().zip([1, 2, 0]) {
        assert_eq!(field.groups(), ["my-group"]);

        assert_eq!(constraints_of(field).len(), count);
        for nested_constraint in constraints_of(field) {
            assert_eq!(nested_constraint.groups(), ["my-group"]);
        }
    }
    Ok(())
}

#[test]
fn testExplicitGroupsOfFieldConstraintsArePreserved() -> TestResult {
    let not_blank: ConstraintRef = shared(NotBlank::new(NotBlankOptions {
        common: in_groups(&["inner"]),
        ..NotBlankOptions::default()
    }));
    let constraint = Collection::new(
        Some(vec![(key("foo"), Field::from(not_blank))]),
        CollectionOptions {
            common: in_groups(&["outer", "inner"]),
            ..CollectionOptions::default()
        },
    )?;

    let (_, foo) = &constraint.fields[0];
    assert_eq!(constraints_of(foo)[0].groups(), ["inner"]);
    Ok(())
}
