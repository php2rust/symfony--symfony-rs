//! Port of WeekTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/WeekTest.php

use php2rs_rustfony_validator::constraints::week::{Week, WeekOptions};
use php2rs_rustfony_validator::exception::{Class, Error};

fn new_week(min: Option<&str>, max: Option<&str>) -> Result<Week, Error> {
    Week::new(WeekOptions {
        min: min.map(str::to_owned),
        max: max.map(str::to_owned),
        ..WeekOptions::default()
    })
}

fn assert_definition_error(result: Result<Week, Error>, message: &str) {
    let Err(error) = result else {
        panic!("expected a ConstraintDefinitionException");
    };
    assert!(matches!(error.class, Class::ConstraintDefinition));
    assert_eq!(error.message, message);
}

#[test]
fn testWithoutArgument() -> Result<(), Error> {
    let week = new_week(None, None)?;
    assert_eq!(week.min, None);
    assert_eq!(week.max, None);
    Ok(())
}

#[test]
fn testConstructor() -> Result<(), Error> {
    let week = new_week(Some("2010-W01"), Some("2010-W02"))?;
    assert_eq!(week.min.as_deref(), Some("2010-W01"));
    assert_eq!(week.max.as_deref(), Some("2010-W02"));
    Ok(())
}

#[test]
fn testMinYearIsAfterMaxYear() {
    assert_definition_error(
        new_week(Some("2011-W01"), Some("2010-W02")),
        "The \"Symfony\\Component\\Validator\\Constraints\\Week\" constraint requires the min week to be less than or equal to the max week.",
    );
}

#[test]
fn testMinWeekIsAfterMaxWeek() {
    assert_definition_error(
        new_week(Some("2010-W02"), Some("2010-W01")),
        "The \"Symfony\\Component\\Validator\\Constraints\\Week\" constraint requires the min week to be less than or equal to the max week.",
    );
}

#[test]
fn testMinAndMaxWeeksAreTheSame() -> Result<(), Error> {
    let week = new_week(Some("2010-W01"), Some("2010-W01"))?;
    assert_eq!(week.min.as_deref(), Some("2010-W01"));
    assert_eq!(week.max.as_deref(), Some("2010-W01"));
    Ok(())
}

#[test]
fn testMinIsBadlyFormatted() {
    assert_definition_error(
        new_week(Some("2010-01"), None),
        "The \"Symfony\\Component\\Validator\\Constraints\\Week\" constraint requires the min week to be in the ISO 8601 format if set.",
    );
}

#[test]
fn testMaxIsBadlyFormatted() {
    assert_definition_error(
        new_week(None, Some("2010-01")),
        "The \"Symfony\\Component\\Validator\\Constraints\\Week\" constraint requires the max week to be in the ISO 8601 format if set.",
    );
}

#[test]
fn testAttributes() {
    use crate::common::{load_attributes, property_constraint};

    let metadata = load_attributes("WeekDummy");

    let a: Week = property_constraint(&metadata, "a");
    assert_eq!(a.min, None);
    assert_eq!(a.max, None);

    let b: Week = property_constraint(&metadata, "b");
    assert_eq!(b.min.as_deref(), Some("2010-W01"));
    assert_eq!(b.max.as_deref(), Some("2010-W02"));
}
