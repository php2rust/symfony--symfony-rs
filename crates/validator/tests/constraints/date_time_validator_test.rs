//! Port of DateTimeValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/DateTimeValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::date_time::{DateTime, DateTimeValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(DateTimeValidator))
}

fn date_time(format: Option<&str>, message: Option<&str>) -> DateTime {
    DateTime::new(
        format.map(str::to_owned),
        message.map(str::to_owned),
        Common::default(),
    )
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &DateTime::default())?;

    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &DateTime::default())?;

    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(&StdClass::object(PhpArray::new()), &DateTime::default());

    assert!(
        matches!(&result, Err(e) if matches!(e.class, Class::UnexpectedValue { .. })),
        "{result:?}"
    );
}

#[test]
fn testDateTimeWithDefaultFormat() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from("1995-05-10 19:33:00"), &DateTime::default())?;

    test.assert_no_violation();

    test.validate(&Value::from("1995-03-24"), &DateTime::default())?;

    test.build_violation("This value is not a valid datetime.")
        .set_parameter("{{ value }}", "\"1995-03-24\"")
        .set_parameter("{{ format }}", "\"Y-m-d H:i:s\"")
        .set_code(DateTime::INVALID_FORMAT_ERROR)
        .assert_raised();
    Ok(())
}

/// `getValidDateTimes()`.
const VALID_DATE_TIMES: &[(&str, &str)] = &[
    ("Y-m-d H:i:s e", "1995-03-24 00:00:00 UTC"),
    ("Y-m-d H:i:s", "2010-01-01 01:02:03"),
    ("Y/m/d H:i", "2010/01/01 01:02"),
    ("F d, Y", "December 31, 1999"),
    ("d-m-Y", "10-05-1995"),
];

#[test]
fn testValidDateTimes() -> Result<(), Error> {
    for &(format, date_time_value) in VALID_DATE_TIMES {
        let constraint = date_time(Some(format), None);

        let mut test = test_case();
        test.validate(&Value::from(date_time_value), &constraint)?;

        test.assert_no_violation();
    }
    Ok(())
}

/// `getInvalidDateTimes()`.
const INVALID_DATE_TIMES: &[(&str, &str, &str)] = &[
    ("Y-m-d", "foobar", DateTime::INVALID_FORMAT_ERROR),
    ("H:i", "00:00:00", DateTime::INVALID_FORMAT_ERROR),
    ("Y-m-d", "2010-01-01 00:00", DateTime::INVALID_FORMAT_ERROR),
    ("Y-m-d e", "2010-01-01 TCU", DateTime::INVALID_FORMAT_ERROR),
    (
        "Y-m-d H:i:s",
        "2010-13-01 00:00:00",
        DateTime::INVALID_DATE_ERROR,
    ),
    (
        "Y-m-d H:i:s",
        "2010-04-32 00:00:00",
        DateTime::INVALID_DATE_ERROR,
    ),
    (
        "Y-m-d H:i:s",
        "2010-02-29 00:00:00",
        DateTime::INVALID_DATE_ERROR,
    ),
    (
        "Y-m-d H:i:s",
        "2010-01-01 24:00:00",
        DateTime::INVALID_TIME_ERROR,
    ),
    (
        "Y-m-d H:i:s",
        "2010-01-01 00:60:00",
        DateTime::INVALID_TIME_ERROR,
    ),
    (
        "Y-m-d H:i:s",
        "2010-01-01 00:00:60",
        DateTime::INVALID_TIME_ERROR,
    ),
    (
        "Y-m-d H:i:s",
        "2010-01-01 00:00:00\0",
        DateTime::INVALID_FORMAT_ERROR,
    ),
    ("Y-m-d", "\0", DateTime::INVALID_FORMAT_ERROR),
];

#[test]
fn testInvalidDateTimes() -> Result<(), Error> {
    for &(format, date_time_value, code) in INVALID_DATE_TIMES {
        let constraint = date_time(Some(format), Some("myMessage"));

        let mut test = test_case();
        test.validate(&Value::from(date_time_value), &constraint)?;

        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{date_time_value}\""))
            .set_parameter("{{ format }}", format!("\"{format}\""))
            .set_code(code)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testInvalidDateTimeNamed() -> Result<(), Error> {
    let constraint = date_time(Some("Y-m-d"), Some("myMessage"));

    let mut test = test_case();
    test.validate(&Value::from("2010-01-01 00:00:00"), &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"2010-01-01 00:00:00\"")
        .set_parameter("{{ format }}", "\"Y-m-d\"")
        .set_code(DateTime::INVALID_FORMAT_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testDateTimeWithTrailingData() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from("1995-05-10 00:00:00"),
        &date_time(Some("Y-m-d+"), None),
    )?;
    test.assert_no_violation();
    Ok(())
}
