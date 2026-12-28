//! Port of CompoundTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CompoundTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::composite::list;
use php2rs_rustfony_validator::constraints::compound::Compound;
use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::sequentially::Sequentially;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::exception::Error;

use crate::common::shared;

const NS: &str = "Symfony\\Component\\Validator\\Tests\\Constraints\\";

fn groups(groups: &[&str]) -> Vec<String> {
    groups.iter().map(|g| (*g).to_owned()).collect()
}

/// `new Sequentially([new NotBlank(), new Length(min: 3)], groups: $groups)`.
fn sequentially(groups: Option<Vec<String>>) -> Result<ConstraintRef, Error> {
    Ok(shared(Sequentially::new(
        list([
            shared(NotBlank::new(NotBlankOptions::default())),
            shared(Length::new(LengthOptions {
                min: Some(3),
                ..LengthOptions::default()
            })?),
        ]),
        Common {
            groups,
            ..Common::default()
        },
    )?))
}

/// `class EmptyCompound`, `new EmptyCompound(...)`.
fn empty_compound(common: Common) -> Result<Compound, Error> {
    Compound::new(format!("{NS}EmptyCompound"), Vec::new(), common)
}

/// `class CompoundWithSequentially`, `new CompoundWithSequentially(...)`.
fn compound_with_sequentially(common: Common) -> Result<Compound, Error> {
    Compound::new(
        format!("{NS}CompoundWithSequentially"),
        vec![sequentially(None)?],
        common,
    )
}

/// `class CompoundWithExplicitlyGroupedSequentially`.
fn compound_with_explicitly_grouped_sequentially(common: Common) -> Result<Compound, Error> {
    Compound::new(
        format!("{NS}CompoundWithExplicitlyGroupedSequentially"),
        vec![sequentially(Some(groups(&["inner"])))?],
        common,
    )
}

#[test]
fn testGroupsAndPayload() -> Result<(), Error> {
    let payload = Value::new_object(StdClass::from_array(PhpArray::new()));
    let compound = empty_compound(Common {
        groups: Some(groups(&["my-group", "my-other-group"])),
        payload: payload.clone(),
    })?;

    assert_eq!(compound.base.groups(), ["my-group", "my-other-group"]);
    assert!(compound.base.payload.identical(&payload));
    Ok(())
}

#[test]
fn testGroupsArePropagatedToNestedCompositeConstraints() -> Result<(), Error> {
    let compound = compound_with_sequentially(Common {
        groups: Some(groups(&["my-group"])),
        ..Common::default()
    })?;

    assert_eq!(compound.base.groups(), ["my-group"]);

    let sequentially = &compound.constraints[0];
    assert!(sequentially.downcast_ref::<Sequentially>().is_some());
    assert_eq!(sequentially.groups(), ["my-group"]);

    for nested_constraint in sequentially.nested_constraints() {
        assert_eq!(nested_constraint.groups(), ["my-group"]);
    }
    Ok(())
}

#[test]
fn testExplicitGroupsOnNestedCompositeArePreserved() -> Result<(), Error> {
    let compound = compound_with_explicitly_grouped_sequentially(Common {
        groups: Some(groups(&["outer", "inner"])),
        ..Common::default()
    })?;

    assert_eq!(compound.base.groups(), ["outer", "inner"]);

    let sequentially = &compound.constraints[0];
    assert!(sequentially.downcast_ref::<Sequentially>().is_some());
    assert_eq!(sequentially.groups(), ["inner"]);

    for nested_constraint in sequentially.nested_constraints() {
        assert_eq!(nested_constraint.groups(), ["inner"]);
    }
    Ok(())
}

/// `class CompoundWithSequentiallyAndValid`.
#[test]
fn testGroupsAreNotPropagatedToValidNestedInSequentially() -> Result<(), Error> {
    let compound = Compound::new(
        format!("{NS}CompoundWithSequentiallyAndValid"),
        vec![shared(Sequentially::new(
            list([
                shared(NotBlank::new(NotBlankOptions::default())),
                shared(Valid::new(Common::default(), Some(false))),
            ]),
            Common::default(),
        )?)],
        Common {
            groups: Some(groups(&["my-group"])),
            ..Common::default()
        },
    )?;

    let sequentially = &compound.constraints[0];
    assert!(sequentially.downcast_ref::<Sequentially>().is_some());
    assert_eq!(sequentially.groups(), ["my-group"]);

    let nested = sequentially.nested_constraints();
    assert_eq!(nested[0].groups(), ["my-group"]);
    assert_eq!(
        nested[1].downcast_ref::<Valid>().map(Valid::groups),
        Some(None)
    );
    Ok(())
}
