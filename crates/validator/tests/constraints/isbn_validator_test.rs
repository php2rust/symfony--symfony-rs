//! Port of IsbnValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IsbnValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::isbn::{Isbn, IsbnOptions, IsbnValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(IsbnValidator))
}

fn of_type(r#type: &str) -> IsbnOptions {
    IsbnOptions {
        r#type: Some(r#type.to_owned()),
        ..IsbnOptions::default()
    }
}

/// `getValidIsbn10()`.
const VALID_ISBN10: [&str; 13] = [
    "2723442284",
    "2723442276",
    "2723455041",
    "2070546810",
    "2711858839",
    "2756406767",
    "2870971648",
    "226623854X",
    "2851806424",
    "0321812700",
    "0-45122-5244",
    "0-4712-92311",
    "0-9752298-0-X",
];

/// `getInvalidIsbn10()`.
const INVALID_ISBN10: [(&str, &str); 14] = [
    ("27234422841", Isbn::TOO_LONG_ERROR),
    ("272344228", Isbn::TOO_SHORT_ERROR),
    ("0-4712-9231", Isbn::TOO_SHORT_ERROR),
    ("1234567890", Isbn::CHECKSUM_FAILED_ERROR),
    ("0987656789", Isbn::CHECKSUM_FAILED_ERROR),
    ("7-35622-5444", Isbn::CHECKSUM_FAILED_ERROR),
    ("0-4X19-92611", Isbn::INVALID_CHARACTERS_ERROR),
    ("X000000050", Isbn::INVALID_CHARACTERS_ERROR),
    ("0X00000009", Isbn::INVALID_CHARACTERS_ERROR),
    ("0_45122_5244", Isbn::INVALID_CHARACTERS_ERROR),
    ("2870#971#648", Isbn::INVALID_CHARACTERS_ERROR),
    ("0-9752298-0-x", Isbn::INVALID_CHARACTERS_ERROR),
    ("1A34567890", Isbn::INVALID_CHARACTERS_ERROR),
    ("2\u{1}70546810", Isbn::INVALID_CHARACTERS_ERROR),
];

/// `getValidIsbn13()`.
const VALID_ISBN13: [&str; 12] = [
    "978-2723442282",
    "978-2723442275",
    "978-2723455046",
    "978-2070546817",
    "978-2711858835",
    "978-2756406763",
    "978-2870971642",
    "978-2266238540",
    "978-2851806420",
    "978-0321812704",
    "978-0451225245",
    "978-0471292319",
];

/// `getInvalidIsbn13()`.
const INVALID_ISBN13: [(&str, &str); 12] = [
    ("978-27234422821", Isbn::TOO_LONG_ERROR),
    ("978-272344228", Isbn::TOO_SHORT_ERROR),
    ("978-2723442-82", Isbn::TOO_SHORT_ERROR),
    ("978-2723442281", Isbn::CHECKSUM_FAILED_ERROR),
    ("978-0321513774", Isbn::CHECKSUM_FAILED_ERROR),
    ("979-0431225385", Isbn::CHECKSUM_FAILED_ERROR),
    ("980-0474292319", Isbn::CHECKSUM_FAILED_ERROR),
    ("0-4X19-92619812", Isbn::INVALID_CHARACTERS_ERROR),
    ("978_2723442282", Isbn::INVALID_CHARACTERS_ERROR),
    ("978#2723442282", Isbn::INVALID_CHARACTERS_ERROR),
    ("978-272C442282", Isbn::INVALID_CHARACTERS_ERROR),
    ("978-2\u{1}70546817", Isbn::INVALID_CHARACTERS_ERROR),
];

/// `getValidIsbn()`.
fn valid_isbn() -> impl Iterator<Item = &'static str> {
    VALID_ISBN10.into_iter().chain(VALID_ISBN13)
}

fn assert_valid(isbn: &str, options: IsbnOptions) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(isbn), &Isbn::new(options))?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(isbn: &str, options: IsbnOptions, code: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(isbn), &Isbn::new(options))?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{isbn}\"").as_str())
        .set_code(code)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Isbn::new(IsbnOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    assert_valid("", IsbnOptions::default())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Isbn::new(IsbnOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

#[test]
fn testValidIsbn10() -> Result<(), Error> {
    for isbn in VALID_ISBN10 {
        assert_valid(isbn, of_type("isbn10"))?;
    }
    Ok(())
}

#[test]
fn testInvalidIsbn10Named() -> Result<(), Error> {
    assert_invalid(
        "978-2723442282",
        IsbnOptions {
            isbn10_message: Some("myMessage".to_owned()),
            ..of_type(Isbn::ISBN_10)
        },
        Isbn::TOO_LONG_ERROR,
    )
}

#[test]
fn testValidIsbn13() -> Result<(), Error> {
    for isbn in VALID_ISBN13 {
        assert_valid(isbn, of_type("isbn13"))?;
    }
    Ok(())
}

#[test]
fn testInvalidIsbn13Named() -> Result<(), Error> {
    for (isbn, code) in INVALID_ISBN13 {
        assert_invalid(
            isbn,
            IsbnOptions {
                isbn13_message: Some("myMessage".to_owned()),
                ..of_type(Isbn::ISBN_13)
            },
            code,
        )?;
    }
    Ok(())
}

#[test]
fn testValidIsbnAny() -> Result<(), Error> {
    for isbn in valid_isbn() {
        assert_valid(isbn, IsbnOptions::default())?;
    }
    Ok(())
}

fn both_message() -> IsbnOptions {
    IsbnOptions {
        both_isbn_message: Some("myMessage".to_owned()),
        ..IsbnOptions::default()
    }
}

#[test]
fn testInvalidIsbnAnyIsbn10() -> Result<(), Error> {
    for (isbn, code) in INVALID_ISBN10 {
        // Too long for an ISBN-10, but not long enough for an ISBN-13
        let code = if code == Isbn::TOO_LONG_ERROR {
            Isbn::TYPE_NOT_RECOGNIZED_ERROR
        } else {
            code
        };
        assert_invalid(isbn, both_message(), code)?;
    }
    Ok(())
}

#[test]
fn testInvalidIsbnAnyIsbn13() -> Result<(), Error> {
    for (isbn, code) in INVALID_ISBN13 {
        // Too short for an ISBN-13, but not short enough for an ISBN-10
        let code = if code == Isbn::TOO_SHORT_ERROR {
            Isbn::TYPE_NOT_RECOGNIZED_ERROR
        } else {
            code
        };
        assert_invalid(isbn, both_message(), code)?;
    }
    Ok(())
}
