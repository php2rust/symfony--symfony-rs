//! Port of TimezoneTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/TimezoneTest.php

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_rustfony_validator::constraints::timezone::{Timezone, TimezoneOptions};
use php2rs_rustfony_validator::exception::{Class, Error};

fn assert_definition_error(options: TimezoneOptions) {
    assert!(matches!(
        Timezone::new(options),
        Err(Error {
            class: Class::ConstraintDefinition,
            ..
        })
    ));
}

#[test]
fn testValidTimezoneConstraints() -> Result<(), Error> {
    Timezone::new(TimezoneOptions::default())?;
    Timezone::new(TimezoneOptions {
        zone: Some(DateTimeZone::ALL),
        ..TimezoneOptions::default()
    })?;
    Timezone::new(TimezoneOptions {
        zone: Some(DateTimeZone::ALL_WITH_BC),
        ..TimezoneOptions::default()
    })?;
    Timezone::new(TimezoneOptions {
        zone: Some(DateTimeZone::PER_COUNTRY),
        country_code: Some("AR".to_owned()),
        ..TimezoneOptions::default()
    })?;
    Ok(())
}

#[test]
fn testExceptionForGroupedTimezonesByCountryWithWrongZone() {
    assert_definition_error(TimezoneOptions {
        zone: Some(DateTimeZone::ALL),
        country_code: Some("AR".to_owned()),
        ..TimezoneOptions::default()
    });
}

#[test]
fn testExceptionForGroupedTimezonesByCountryWithoutZone() {
    assert_definition_error(TimezoneOptions {
        country_code: Some("AR".to_owned()),
        ..TimezoneOptions::default()
    });
}

const INVALID_ZONES: [i64; 3] = [-1, 0, DateTimeZone::ALL_WITH_BC + 1];

#[test]
fn testExceptionForInvalidGroupedTimezones() {
    for zone in INVALID_ZONES {
        assert_definition_error(TimezoneOptions {
            zone: Some(zone),
            ..TimezoneOptions::default()
        });
    }
}

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("TimezoneDummy");

    let a: Timezone = property_constraint(&metadata, "a");
    assert_eq!(a.zone, DateTimeZone::ALL);

    let b: Timezone = property_constraint(&metadata, "b");
    assert_eq!(b.zone, DateTimeZone::PER_COUNTRY);
    assert_eq!(b.country_code.as_deref(), Some("DE"));
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("TimezoneDummy"));

    let c: Timezone = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
