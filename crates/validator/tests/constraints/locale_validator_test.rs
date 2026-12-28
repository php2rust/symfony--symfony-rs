//! Port of LocaleValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LocaleValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::locale::{Locale, LocaleOptions, LocaleValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

/// `INTL_MAX_LOCALE_LEN`.
const INTL_MAX_LOCALE_LEN: usize = 156;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(LocaleValidator))
}

fn with_message(canonicalize: Option<bool>) -> Locale {
    Locale::new(LocaleOptions {
        message: Some("myMessage".to_owned()),
        canonicalize,
        ..LocaleOptions::default()
    })
}

fn assert_valid(value: &str, constraint: &Locale) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(value: &str, constraint: &Locale) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
        .set_code(Locale::NO_SUCH_LOCALE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Locale::new(LocaleOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &Locale::new(LocaleOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Locale::new(LocaleOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

const VALID_LOCALES: [&str; 7] = [
    "en", "en_US", "pt", "pt_PT", "zh_Hans", "tl_PH", "fil_PH", // alias for "tl_PH"
];

#[test]
fn testValidLocales() -> Result<(), Error> {
    for value in VALID_LOCALES {
        assert_valid(value, &Locale::new(LocaleOptions::default()))?;
    }
    Ok(())
}

const INVALID_LOCALES: [&str; 2] = ["baz", "foobar"];

#[test]
fn testInvalidLocales() -> Result<(), Error> {
    for value in INVALID_LOCALES {
        assert_invalid(value, &with_message(None))?;
    }
    Ok(())
}

#[test]
fn testTooLongLocale() -> Result<(), Error> {
    assert_invalid(&"a".repeat(INTL_MAX_LOCALE_LEN + 1), &with_message(None))
}

const UNCANONICALIZED_LOCALES: [&str; 6] = [
    "en-US",
    "es-AR",
    "fr_FR.utf8",
    "FR-fr.utf8",
    "en_US.ISO-8859-1",
    "zh-hans-cn",
];

/// `getInvalidUncanonicalizedLocales()`.
const INVALID_UNCANONICALIZED_LOCALES: [&str; 6] = [
    "en_US.UTF-8/x",
    "en_US.UTF-8\n",
    "en\0US",
    "en-u-<x>",
    "en@x;y=z",
    ".UTF-8",
];

#[test]
fn testInvalidLocalesWithCanonicalization() -> Result<(), Error> {
    for value in INVALID_UNCANONICALIZED_LOCALES {
        assert_invalid(value, &with_message(None))?;
    }
    Ok(())
}

#[test]
fn testValidLocalesWithCanonicalization() -> Result<(), Error> {
    for value in UNCANONICALIZED_LOCALES {
        assert_valid(value, &with_message(None))?;
    }
    Ok(())
}

#[test]
fn testValidLocalesWithoutCanonicalization() -> Result<(), Error> {
    for value in VALID_LOCALES {
        assert_valid(value, &with_message(Some(false)))?;
    }
    Ok(())
}

#[test]
fn testInvalidLocalesWithoutCanonicalization() -> Result<(), Error> {
    for value in UNCANONICALIZED_LOCALES {
        assert_invalid(value, &with_message(Some(false)))?;
    }
    Ok(())
}

#[test]
fn testInvalidLocaleWithoutCanonicalizationNamed() -> Result<(), Error> {
    assert_invalid("en-US", &with_message(Some(false)))
}
