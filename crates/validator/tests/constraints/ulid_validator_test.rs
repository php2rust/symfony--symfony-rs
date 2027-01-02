//! Port of UlidValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/UlidValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::ulid::{Ulid, UlidOptions, UlidValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(UlidValidator))
}

fn ulid(message: Option<&str>, format: Option<&str>) -> Ulid {
    match Ulid::new(UlidOptions {
        message: message.map(str::to_owned),
        format: format.map(str::to_owned),
        ..UlidOptions::default()
    }) {
        Ok(ulid) => ulid,
        Err(error) => panic!("{error:?}"),
    }
}

fn assert_valid(value: &str, constraint: &Ulid) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(value: &str, format: &str, code: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::from(value),
        &ulid(Some("testMessage"), Some(format)),
    )?;
    let mut parameters = PhpArray::new();
    parameters.insert("{{ value }}", Value::from(format!("\"{value}\"").as_str()));
    parameters.insert("{{ format }}", Value::from(format));
    test.build_violation("testMessage")
        .set_parameters(parameters)
        .set_code(code)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &ulid(None, None))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    assert_valid("", &ulid(None, None))
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &ulid(None, None),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

#[test]
fn testValidUlid() -> Result<(), Error> {
    assert_valid("01ARZ3NDEKTSV4RRFFQ69G5FAV", &ulid(None, None))
}

#[test]
fn testValidUlidAsBase58() -> Result<(), Error> {
    assert_valid(
        "1CCD2w4mK2m455S2BAXFht",
        &ulid(None, Some(Ulid::FORMAT_BASE_58)),
    )
}

#[test]
fn testLargestBase58Ulid() -> Result<(), Error> {
    assert_valid(
        "YcVfxkQb6JRzqk5kF2tNLv",
        &ulid(None, Some(Ulid::FORMAT_BASE_58)),
    )
}

#[test]
fn testValidUlidAsRfc4122() -> Result<(), Error> {
    assert_valid(
        "01912bf3-feff-fa6c-00f2-90d2f2e00564",
        &ulid(None, Some(Ulid::FORMAT_RFC_4122)),
    )
}

/// `getInvalidUlids()`.
const INVALID_ULIDS: [(&str, &str); 5] = [
    ("01ARZ3NDEKTSV4RRFFQ69G5FA", Ulid::TOO_SHORT_ERROR),
    ("01ARZ3NDEKTSV4RRFFQ69G5FAVA", Ulid::TOO_LONG_ERROR),
    ("01ARZ3NDEKTSV4RRFFQ69G5FAO", Ulid::INVALID_CHARACTERS_ERROR),
    ("Z1ARZ3NDEKTSV4RRFFQ69G5FAV", Ulid::TOO_LARGE_ERROR),
    ("not-even-ulid-like", Ulid::TOO_SHORT_ERROR),
];

#[test]
fn testInvalidUlid() -> Result<(), Error> {
    for (value, code) in INVALID_ULIDS {
        assert_invalid(value, Ulid::FORMAT_BASE_32, code)?;
    }
    Ok(())
}

/// `getInvalidBase58Ulids()`.
const INVALID_BASE58_ULIDS: [(&str, &str); 5] = [
    ("1CCD2w4mK2m455S2BAXFh", Ulid::TOO_SHORT_ERROR),
    ("1CCD2w4mK2m455S2BAXFhttt", Ulid::TOO_LONG_ERROR),
    ("YcVfxkQb6JRzqk5kF2tNLw", Ulid::TOO_LARGE_ERROR),
    ("1CCD2w4mK2m455S2BAXFhO", Ulid::INVALID_CHARACTERS_ERROR),
    ("not-even-ulid-like", Ulid::TOO_SHORT_ERROR),
];

#[test]
fn testInvalidBase58Ulid() -> Result<(), Error> {
    for (value, code) in INVALID_BASE58_ULIDS {
        assert_invalid(value, Ulid::FORMAT_BASE_58, code)?;
    }
    Ok(())
}

/// `getInvalidRfc4122Ulids()`.
const INVALID_RFC4122_ULIDS: [(&str, &str); 6] = [
    ("01912bf3-f5b7-e55d", Ulid::TOO_SHORT_ERROR),
    (
        "01912bf3-f5b7-e55d-d21f-5ef032cd8e29999999",
        Ulid::TOO_LONG_ERROR,
    ),
    (
        "01912bf3-f5b7-e55d-d21f-5ef032cd8eZZ",
        Ulid::INVALID_CHARACTERS_ERROR,
    ),
    ("not-even-ulid-like", Ulid::TOO_SHORT_ERROR),
    (
        "01912bf30feff0fa6c000f2090d2f2e00564",
        Ulid::INVALID_FORMAT_ERROR,
    ),
    (
        "019-2bf3-feff-fa6c-00f2-90d2f2e00564",
        Ulid::INVALID_FORMAT_ERROR,
    ),
];

#[test]
fn testInvalidInvalid4122Ulid() -> Result<(), Error> {
    for (value, code) in INVALID_RFC4122_ULIDS {
        assert_invalid(value, Ulid::FORMAT_RFC_4122, code)?;
    }
    Ok(())
}

#[test]
fn testInvalidUlidNamed() -> Result<(), Error> {
    assert_invalid(
        "01ARZ3NDEKTSV4RRFFQ69G5FA",
        Ulid::FORMAT_BASE_32,
        Ulid::TOO_SHORT_ERROR,
    )
}
