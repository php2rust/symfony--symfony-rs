//! Port of TimeValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/TimeValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::time::{Time, TimeOptions, TimeValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(TimeValidator))
}

fn without_seconds() -> Time {
    Time::new(TimeOptions {
        with_seconds: Some(false),
        ..TimeOptions::default()
    })
}

fn assert_invalid(time: &str, constraint: &Time, message: &str, code: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(time), constraint)?;
    test.build_violation(message)
        .set_parameter("{{ value }}", format!("\"{time}\"").as_str())
        .set_code(code)
        .assert_raised();
    Ok(())
}

const MESSAGE: &str = "This value is not a valid time.";

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Time::new(TimeOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testDefaultWithSeconds() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from("10:15:25"), &Time::new(TimeOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &Time::new(TimeOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Time::new(TimeOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue { .. })
    ));
}

const VALID_TIMES: [&str; 3] = ["01:02:03", "00:00:00", "23:59:59"];

#[test]
fn testValidTimes() -> Result<(), Error> {
    for time in VALID_TIMES {
        let mut test = test_case();
        test.validate(&Value::from(time), &Time::new(TimeOptions::default()))?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidTimesWithNewLine() -> Result<(), Error> {
    for time in VALID_TIMES {
        assert_invalid(
            &format!("{time}\n"),
            &Time::new(TimeOptions::default()),
            MESSAGE,
            Time::INVALID_FORMAT_ERROR,
        )?;
    }
    Ok(())
}

const VALID_TIMES_WITHOUT_SECONDS: [&str; 3] = ["01:02", "00:00", "23:59"];

#[test]
fn testValidTimesWithoutSeconds() -> Result<(), Error> {
    for time in VALID_TIMES_WITHOUT_SECONDS {
        let mut test = test_case();
        test.validate(&Value::from(time), &without_seconds())?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidTimesWithoutSecondsWithNewLine() -> Result<(), Error> {
    for time in VALID_TIMES_WITHOUT_SECONDS {
        assert_invalid(
            &format!("{time}\n"),
            &without_seconds(),
            MESSAGE,
            Time::INVALID_FORMAT_ERROR,
        )?;
    }
    Ok(())
}

/// `getInvalidTimesWithoutSeconds`: times without seconds against the
/// default `Time`.
const INVALID_TIMES_WITHOUT_SECONDS: [&str; 3] = ["01:02", "00:00", "23:59"];

#[test]
fn testInvalidTimesWithoutSeconds() -> Result<(), Error> {
    for time in INVALID_TIMES_WITHOUT_SECONDS {
        let constraint = Time::new(TimeOptions::default());
        assert_invalid(
            time,
            &constraint,
            &constraint.message,
            Time::INVALID_FORMAT_ERROR,
        )?;
    }
    Ok(())
}

const INVALID_TIMES: [(&str, &str); 7] = [
    ("foobar", Time::INVALID_FORMAT_ERROR),
    ("foobar 12:34:56", Time::INVALID_FORMAT_ERROR),
    ("12:34:56 foobar", Time::INVALID_FORMAT_ERROR),
    ("00:00", Time::INVALID_FORMAT_ERROR),
    ("24:00:00", Time::INVALID_TIME_ERROR),
    ("00:60:00", Time::INVALID_TIME_ERROR),
    ("00:00:60", Time::INVALID_TIME_ERROR),
];

#[test]
fn testInvalidTimes() -> Result<(), Error> {
    for (time, code) in INVALID_TIMES {
        let constraint = Time::new(TimeOptions {
            message: Some("myMessage".to_owned()),
            ..TimeOptions::default()
        });
        assert_invalid(time, &constraint, "myMessage", code)?;
    }
    Ok(())
}
