//! Port of TimezoneTest.php. `testAttributes` waits for the
//! `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/TimezoneTest.php

use php_date::DateTimeZone;
use symfony_validator::constraints::timezone::{Timezone, TimezoneOptions};
use symfony_validator::exception::{Class, Error};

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
