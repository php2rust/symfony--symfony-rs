//! Port of DateValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/DateValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::date::{Date, DateValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(DateValidator))
}

fn my_message() -> Date {
    Date::new(Some("myMessage"), Common::default())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Date::default_constraint())?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &Date::default_constraint())?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Date::default_constraint(),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue { .. })
    ));
}

const VALID_DATES: [&str; 3] = ["2010-01-01", "1955-12-12", "2030-05-31"];

#[test]
fn testValidDates() -> Result<(), Error> {
    for date in VALID_DATES {
        let mut test = test_case();
        test.validate(&Value::from(date), &Date::default_constraint())?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidDatesWithNewLine() -> Result<(), Error> {
    for date in VALID_DATES {
        let mut test = test_case();
        test.validate(&Value::from(format!("{date}\n").as_str()), &my_message())?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{date}\n\"").as_str())
            .set_code(Date::INVALID_FORMAT_ERROR)
            .assert_raised();
    }
    Ok(())
}

const INVALID_DATES: [(&str, &str); 6] = [
    ("foobar", Date::INVALID_FORMAT_ERROR),
    ("foobar 2010-13-01", Date::INVALID_FORMAT_ERROR),
    ("2010-13-01 foobar", Date::INVALID_FORMAT_ERROR),
    ("2010-13-01", Date::INVALID_DATE_ERROR),
    ("2010-04-32", Date::INVALID_DATE_ERROR),
    ("2010-02-29", Date::INVALID_DATE_ERROR),
];

#[test]
fn testInvalidDates() -> Result<(), Error> {
    for (date, code) in INVALID_DATES {
        let mut test = test_case();
        test.validate(&Value::from(date), &my_message())?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{date}\"").as_str())
            .set_code(code)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testInvalidDateNamed() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from("foobar"), &my_message())?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", "\"foobar\"")
        .set_code(Date::INVALID_FORMAT_ERROR)
        .assert_raised();
    Ok(())
}
