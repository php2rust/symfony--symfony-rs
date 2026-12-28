//! Port of LanguageValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/LanguageValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::language::{
    Language, LanguageOptions, LanguageValidator,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(LanguageValidator))
}

fn assert_valid(value: &str, constraint: &Language) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(value: &str, constraint: &Language) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
        .set_code(Language::NO_SUCH_LANGUAGE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Language::new(LanguageOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &Language::new(LanguageOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Language::new(LanguageOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

const VALID_LANGUAGES: [&str; 2] = ["en", "my"];

#[test]
fn testValidLanguages() -> Result<(), Error> {
    for value in VALID_LANGUAGES {
        assert_valid(value, &Language::new(LanguageOptions::default()))?;
    }
    Ok(())
}

const INVALID_LANGUAGES: [&str; 2] = ["EN", "foobar"];

#[test]
fn testInvalidLanguages() -> Result<(), Error> {
    for value in INVALID_LANGUAGES {
        assert_invalid(
            value,
            &Language::new(LanguageOptions {
                message: Some("myMessage".to_owned()),
                ..LanguageOptions::default()
            }),
        )?;
    }
    Ok(())
}

const VALID_ALPHA3_LANGUAGES: [&str; 3] = ["deu", "eng", "fra"];

#[test]
fn testValidAlpha3Languages() -> Result<(), Error> {
    for value in VALID_ALPHA3_LANGUAGES {
        assert_valid(
            value,
            &Language::new(LanguageOptions {
                alpha3: Some(true),
                ..LanguageOptions::default()
            }),
        )?;
    }
    Ok(())
}

const INVALID_ALPHA3_LANGUAGES: [&str; 4] = ["foobar", "en", "ZZZ", "zzz"];

#[test]
fn testInvalidAlpha3Languages() -> Result<(), Error> {
    for value in INVALID_ALPHA3_LANGUAGES {
        assert_invalid(
            value,
            &Language::new(LanguageOptions {
                alpha3: Some(true),
                message: Some("myMessage".to_owned()),
                ..LanguageOptions::default()
            }),
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidAlpha3LanguageNamed() -> Result<(), Error> {
    assert_invalid(
        "DE",
        &Language::new(LanguageOptions {
            alpha3: Some(true),
            message: Some("myMessage".to_owned()),
            ..LanguageOptions::default()
        }),
    )
}

/// `\Locale::setDefault(...)` first in PHP; `exists()` does not read the
/// default locale, so the answer is the same.
#[test]
fn testValidateUsingCountrySpecificLocale() -> Result<(), Error> {
    assert_valid("en", &Language::new(LanguageOptions::default()))
}
