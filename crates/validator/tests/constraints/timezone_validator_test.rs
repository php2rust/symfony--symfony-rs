//! Port of TimezoneValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/TimezoneValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::intl::{IntlTimeZone, UNKNOWN_ZONE_ID};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::timezone::{
    Timezone, TimezoneOptions, TimezoneValidator,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(TimezoneValidator))
}

fn timezone(options: TimezoneOptions) -> Result<Timezone, Error> {
    Timezone::new(options)
}

fn with_message(options: TimezoneOptions) -> Result<Timezone, Error> {
    Timezone::new(TimezoneOptions {
        message: Some("myMessage".to_owned()),
        ..options
    })
}

fn assert_valid(value: &str, constraint: &Timezone) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(value: &str, constraint: &Timezone, code: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
        .set_code(code)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &timezone(TimezoneOptions::default())?)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &timezone(TimezoneOptions::default())?)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() -> Result<(), Error> {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &timezone(TimezoneOptions::default())?,
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
    Ok(())
}

const VALID_TIMEZONES: [&str; 17] = [
    // ICU standard (alias/BC in PHP)
    "Etc/UTC",
    "Etc/GMT",
    "America/Buenos_Aires",
    // PHP standard (alias in ICU)
    "UTC",
    "America/Argentina/Buenos_Aires",
    // not deprecated in ICU
    "America/Toronto",
    // previously expired in ICU
    "Europe/Saratov",
    // standard
    "America/Barbados",
    "America/Toronto",
    "Antarctica/Syowa",
    "Africa/Douala",
    "Atlantic/Canary",
    "Asia/Gaza",
    "Australia/Sydney",
    "Europe/Copenhagen",
    "Europe/Paris",
    "Pacific/Noumea",
];

#[test]
fn testValidTimezones() -> Result<(), Error> {
    for value in VALID_TIMEZONES {
        assert_valid(value, &timezone(TimezoneOptions::default())?)?;
    }
    Ok(())
}

const VALID_GROUPED_TIMEZONES: [(&str, i64); 15] = [
    (
        "America/Buenos_Aires",
        DateTimeZone::AMERICA | DateTimeZone::AUSTRALIA,
    ), // icu
    ("America/Argentina/Buenos_Aires", DateTimeZone::AMERICA), // php
    ("America/Argentina/Cordoba", DateTimeZone::AMERICA),
    ("America/Barbados", DateTimeZone::AMERICA),
    ("Africa/Cairo", DateTimeZone::AFRICA),
    ("Atlantic/Cape_Verde", DateTimeZone::ATLANTIC),
    ("Europe/Bratislava", DateTimeZone::EUROPE),
    ("Indian/Christmas", DateTimeZone::INDIAN),
    ("Pacific/Kiritimati", DateTimeZone::ALL),
    ("Pacific/Kiritimati", DateTimeZone::ALL_WITH_BC),
    ("Pacific/Kiritimati", DateTimeZone::PACIFIC),
    ("Arctic/Longyearbyen", DateTimeZone::ARCTIC),
    ("Asia/Beirut", DateTimeZone::ASIA),
    (
        "Atlantic/Bermuda",
        DateTimeZone::ASIA | DateTimeZone::ATLANTIC,
    ),
    (
        "Atlantic/Azores",
        DateTimeZone::ATLANTIC | DateTimeZone::ASIA,
    ),
];

#[test]
fn testValidGroupedTimezones() -> Result<(), Error> {
    for (value, zone) in VALID_GROUPED_TIMEZONES {
        assert_valid(
            value,
            &timezone(TimezoneOptions {
                zone: Some(zone),
                ..TimezoneOptions::default()
            })?,
        )?;
    }
    Ok(())
}

const INVALID_TIMEZONES: [&str; 4] = [
    "Buenos_Aires/America",
    "Buenos_Aires/Argentina/America",
    "Mayotte/Indian",
    "foobar",
];

#[test]
fn testInvalidTimezoneWithoutZone() -> Result<(), Error> {
    for value in INVALID_TIMEZONES {
        assert_invalid(
            value,
            &with_message(TimezoneOptions::default())?,
            Timezone::TIMEZONE_IDENTIFIER_ERROR,
        )?;
    }
    Ok(())
}

const INVALID_GROUPED_TIMEZONES: [(&str, i64); 9] = [
    (
        "America/Buenos_Aires",
        DateTimeZone::ASIA | DateTimeZone::AUSTRALIA,
    ), // icu
    ("America/Argentina/Buenos_Aires", DateTimeZone::EUROPE), // php
    ("Antarctica/McMurdo", DateTimeZone::AMERICA),
    ("America/Barbados", DateTimeZone::ANTARCTICA),
    ("Europe/Kiev", DateTimeZone::ARCTIC),
    ("Asia/Ho_Chi_Minh", DateTimeZone::INDIAN),
    (
        "Asia/Ho_Chi_Minh",
        DateTimeZone::INDIAN | DateTimeZone::ANTARCTICA,
    ),
    ("UTC", DateTimeZone::EUROPE),
    ("Etc/UTC", DateTimeZone::EUROPE),
];

#[test]
fn testInvalidGroupedTimezones() -> Result<(), Error> {
    for (value, zone) in INVALID_GROUPED_TIMEZONES {
        assert_invalid(
            value,
            &with_message(TimezoneOptions {
                zone: Some(zone),
                ..TimezoneOptions::default()
            })?,
            Timezone::TIMEZONE_IDENTIFIER_IN_ZONE_ERROR,
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidGroupedTimezoneNamed() -> Result<(), Error> {
    assert_invalid(
        "Europe/Berlin",
        &with_message(TimezoneOptions {
            zone: Some(DateTimeZone::AMERICA),
            ..TimezoneOptions::default()
        })?,
        Timezone::TIMEZONE_IDENTIFIER_IN_ZONE_ERROR,
    )
}

fn per_country(country: &str) -> TimezoneOptions {
    TimezoneOptions {
        zone: Some(DateTimeZone::PER_COUNTRY),
        country_code: Some(country.to_owned()),
        ..TimezoneOptions::default()
    }
}

const VALID_GROUPED_TIMEZONES_BY_COUNTRY: [(&str, &str); 18] = [
    ("America/Buenos_Aires", "AR"),           // icu
    ("America/Argentina/Buenos_Aires", "AR"), // php
    ("America/Argentina/Cordoba", "AR"),
    ("America/Barbados", "BB"),
    ("Africa/Cairo", "EG"),
    ("Arctic/Longyearbyen", "SJ"),
    ("Asia/Beirut", "LB"),
    ("Atlantic/Azores", "PT"),
    ("Atlantic/Bermuda", "BM"),
    ("Atlantic/Cape_Verde", "CV"),
    ("Australia/Sydney", "AU"),
    ("Australia/Melbourne", "AU"),
    ("Europe/Bratislava", "SK"),
    ("Europe/Paris", "FR"),
    ("Europe/Madrid", "ES"),
    ("Europe/Monaco", "MC"),
    ("Indian/Christmas", "CX"),
    ("Pacific/Kiritimati", "KI"),
];

#[test]
fn testValidGroupedTimezonesByCountry() -> Result<(), Error> {
    for (value, country) in VALID_GROUPED_TIMEZONES_BY_COUNTRY {
        assert_valid(value, &timezone(per_country(country))?)?;
    }
    Ok(())
}

const INVALID_GROUPED_TIMEZONES_BY_COUNTRY: [(&str, &str); 5] = [
    ("America/Argentina/Cordoba", "FR"),
    ("America/Barbados", "PT"),
    ("Europe/Bern", "FR"),
    ("Etc/UTC", "NL"),
    ("Europe/Amsterdam", "AC"), // "AC" has no timezones, but is a valid country code
];

#[test]
fn testInvalidGroupedTimezonesByCountry() -> Result<(), Error> {
    for (value, country) in INVALID_GROUPED_TIMEZONES_BY_COUNTRY {
        assert_invalid(
            value,
            &with_message(per_country(country))?,
            Timezone::TIMEZONE_IDENTIFIER_IN_COUNTRY_ERROR,
        )?;
    }
    Ok(())
}

#[test]
fn testGroupedTimezonesWithInvalidCountry() -> Result<(), Error> {
    assert_invalid(
        "Europe/Amsterdam",
        &with_message(per_country("foobar"))?,
        Timezone::TIMEZONE_IDENTIFIER_IN_COUNTRY_ERROR,
    )
}

const DEPRECATED_TIMEZONES: [&str; 14] = [
    "Australia/ACT",
    "Australia/LHI",
    "Australia/Queensland",
    "Canada/Eastern",
    "Canada/Central",
    "Canada/Mountain",
    "Canada/Pacific",
    "CET",
    "GMT",
    "Etc/Greenwich",
    "Etc/UCT",
    "Etc/Universal",
    "Etc/Zulu",
    "US/Pacific",
];

#[test]
fn testDeprecatedTimezonesAreValidWithBC() -> Result<(), Error> {
    let with_bc = DateTimeZone::list_identifiers(DateTimeZone::ALL_WITH_BC, None)
        .map_err(|error| Error::new(Class::Runtime, error.message()))?;
    for value in DEPRECATED_TIMEZONES {
        // Skipped upstream when the zone is not in the timezone database.
        if !with_bc.iter().any(|id| id == value) {
            continue;
        }
        assert_valid(
            value,
            &timezone(TimezoneOptions {
                zone: Some(DateTimeZone::ALL_WITH_BC),
                ..TimezoneOptions::default()
            })?,
        )?;
    }
    Ok(())
}

#[test]
fn testDeprecatedTimezonesAreInvalidWithoutBC() -> Result<(), Error> {
    for value in DEPRECATED_TIMEZONES {
        assert_invalid(
            value,
            &with_message(TimezoneOptions::default())?,
            Timezone::TIMEZONE_IDENTIFIER_ERROR,
        )?;
    }
    Ok(())
}

/// Skipped upstream from ICU tzdata 2017 on: "Europe/Saratov" is known
/// again. The ICU 78.3 data of php-intl is 2026a, so this checks the
/// reason for the skip, and that `intlCompatible` then accepts it.
#[test]
fn testIntlCompatibility() -> Result<(), Error> {
    let saratov = IntlTimeZone::create_time_zone("Europe/Saratov")
        .map_err(|error| Error::new(Class::Runtime, error.to_string()))?;
    assert_ne!(saratov.get_id(), UNKNOWN_ZONE_ID);
    assert_valid(
        "Europe/Saratov",
        &with_message(TimezoneOptions {
            intl_compatible: Some(true),
            ..TimezoneOptions::default()
        })?,
    )
}
