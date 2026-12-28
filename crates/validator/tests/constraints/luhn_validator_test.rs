//! Port of LuhnValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LuhnValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::luhn::{Luhn, LuhnValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(LuhnValidator))
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Luhn::default_constraint())?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &Luhn::default_constraint())?;
    test.assert_no_violation();
    Ok(())
}

/// `getValidNumbers()`.
const VALID_NUMBERS: [&str; 18] = [
    "42424242424242424242",
    "378282246310005",
    "371449635398431",
    "378734493671000",
    "5610591081018250",
    "30569309025904",
    "38520000023237",
    "6011111111111117",
    "6011000990139424",
    "3530111333300000",
    "3566002020360505",
    "5555555555554444",
    "5105105105105100",
    "4111111111111111",
    "4012888888881881",
    "4222222222222",
    "5019717010103742",
    "6331101999990016",
];

#[test]
fn testValidNumbers() -> Result<(), Error> {
    for number in VALID_NUMBERS {
        let mut test = test_case();
        test.validate(&Value::from(number), &Luhn::default_constraint())?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `getInvalidNumbers()`.
const INVALID_NUMBERS: [(&str, &str); 5] = [
    ("1234567812345678", Luhn::CHECKSUM_FAILED_ERROR),
    ("4222222222222222", Luhn::CHECKSUM_FAILED_ERROR),
    ("0000000000000000", Luhn::CHECKSUM_FAILED_ERROR),
    ("000000!000000000", Luhn::INVALID_CHARACTERS_ERROR),
    ("42-22222222222222", Luhn::INVALID_CHARACTERS_ERROR),
];

#[test]
fn testInvalidNumbers() -> Result<(), Error> {
    for (number, code) in INVALID_NUMBERS {
        let mut test = test_case();
        let constraint = Luhn::new(Some("myMessage"), Common::default());
        test.validate(&Value::from(number), &constraint)?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{number}\"").as_str())
            .set_code(code)
            .assert_raised();
    }
    Ok(())
}

/// `getInvalidTypes()`: PHP reads the long numbers as floats.
fn invalid_types() -> [Value; 5] {
    [
        Value::Int(0),
        Value::Int(123),
        Value::Float(42_424_242_424_242_424_242.0),
        Value::Int(378_282_246_310_005),
        Value::Int(371_449_635_398_431),
    ]
}

#[test]
fn testInvalidTypes() {
    for number in invalid_types() {
        let mut test = test_case();
        let result = test.validate(&number, &Luhn::default_constraint());
        assert!(matches!(
            result,
            Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
        ));
    }
}
