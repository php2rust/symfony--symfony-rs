//! Port of WeekValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/WeekValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{StdClass, StringableObject};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::week::{Week, WeekOptions, WeekValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

const STRINGABLE_VALUE: &str =
    "Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\StringableValue";

const INVALID_FORMAT: &str = "This value does not represent a valid week in the ISO 8601 format.";

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(WeekValidator))
}

fn week(options: WeekOptions) -> Week {
    match Week::new(options) {
        Ok(week) => week,
        Err(error) => panic!("{error:?}"),
    }
}

fn bounds(min: Option<&str>, max: Option<&str>) -> Week {
    week(WeekOptions {
        min: min.map(str::to_owned),
        max: max.map(str::to_owned),
        ..WeekOptions::default()
    })
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &week(WeekOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &week(WeekOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testWeekIsValidWeekNumber() -> Result<(), Error> {
    let cases = [
        // 2015 has 53 weeks
        (Value::from("2015-W53"), false),
        // 2020 also has 53 weeks
        (Value::from("2020-W53"), false),
        // 2024 has 52 weeks
        (Value::from("2024-W53"), true),
        // 0070 has 52 weeks, unlike 1970
        (Value::from("0070-W53"), true),
        // 0099 has 53 weeks, unlike 1999
        (Value::from("0099-W53"), false),
        // outside the 32-bit timestamp range
        (Value::from("9998-W53"), false),
        (Value::from("9999-W53"), true),
        (
            Value::new_object(StringableObject::new(STRINGABLE_VALUE, "2024-W53")),
            true,
        ),
    ];
    for (value, expected_violation) in cases {
        let mut test = test_case();
        test.validate(&value, &week(WeekOptions::default()))?;
        if expected_violation {
            test.build_violation("This value is not a valid week.")
                .set_code(Week::INVALID_WEEK_NUMBER_ERROR)
                .set_parameter("{{ value }}", value)
                .assert_raised();
        } else {
            test.assert_no_violation();
        }
    }
    Ok(())
}

#[test]
fn testBounds() -> Result<(), Error> {
    let constraint = bounds(Some("2015-W10"), Some("2016-W25"));
    let mut test = test_case();

    test.validate(&Value::from("2015-W10"), &constraint)?;
    test.assert_no_violation();

    test.validate(&Value::from("2016-W25"), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testTooLow() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from("2015-W08"), &bounds(Some("2015-W10"), None))?;
    test.build_violation("This value should not be before week \"{{ min }}\".")
        .set_invalid_value("2015-W08")
        .set_parameter("{{ min }}", "2015-W10")
        .set_code(Week::TOO_LOW_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testTooHigh() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from("2016-W30"), &bounds(None, Some("2016-W25")))?;
    test.build_violation("This value should not be after week \"{{ max }}\".")
        .set_invalid_value("2016-W30")
        .set_parameter("{{ max }}", "2016-W25")
        .set_code(Week::TOO_HIGH_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testWithNewLine() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from("2015-W10\n"), &week(WeekOptions::default()))?;
    test.build_violation(INVALID_FORMAT)
        .set_code(Week::INVALID_FORMAT_ERROR)
        .assert_raised();
    Ok(())
}

const INVALID_VALUES: [&str; 7] = [
    "1970-01",
    "1970-W00",
    "1970-W54",
    "1970-W100",
    "1970-W01-01",
    "-W01",
    "24-W01",
];

#[test]
fn testInvalidValues() -> Result<(), Error> {
    for value in INVALID_VALUES {
        let mut test = test_case();
        test.validate(&Value::from(value), &week(WeekOptions::default()))?;
        test.build_violation(INVALID_FORMAT)
            .set_code(Week::INVALID_FORMAT_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testNonStringValues() {
    let values = [
        Value::Bool(true),
        Value::Bool(false),
        Value::Int(1),
        Value::Float(1.1),
        Value::Array(PhpArray::new()),
        Value::new_object(StdClass::from_array(PhpArray::new())),
    ];
    for value in values {
        let mut test = test_case();
        let result = test.validate(&value, &week(WeekOptions::default()));
        let Err(error) = result else {
            panic!("expected an UnexpectedValueException for {value:?}");
        };
        assert!(matches!(error.class, Class::UnexpectedValue { .. }));
        assert!(
            error
                .message
                .starts_with("Expected argument of type \"string\", \""),
            "{}",
            error.message
        );
    }
}
