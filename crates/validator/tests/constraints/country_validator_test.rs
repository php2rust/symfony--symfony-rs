//! Port of CountryValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CountryValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::country::{Country, CountryOptions, CountryValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CountryValidator))
}

fn assert_valid(value: &str, constraint: &Country) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(value: &str, constraint: &Country) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
        .set_code(Country::NO_SUCH_COUNTRY_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Country::new(CountryOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &Country::new(CountryOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Country::new(CountryOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

const VALID_COUNTRIES: [&str; 3] = ["GB", "AT", "MY"];

#[test]
fn testValidCountries() -> Result<(), Error> {
    for value in VALID_COUNTRIES {
        assert_valid(value, &Country::new(CountryOptions::default()))?;
    }
    Ok(())
}

const INVALID_COUNTRIES: [&str; 2] = ["foobar", "EN"];

#[test]
fn testInvalidCountries() -> Result<(), Error> {
    for value in INVALID_COUNTRIES {
        assert_invalid(
            value,
            &Country::new(CountryOptions {
                message: Some("myMessage".to_owned()),
                ..CountryOptions::default()
            }),
        )?;
    }
    Ok(())
}

const VALID_ALPHA3_COUNTRIES: [&str; 3] = ["GBR", "ATA", "MYT"];

#[test]
fn testValidAlpha3Countries() -> Result<(), Error> {
    for value in VALID_ALPHA3_COUNTRIES {
        assert_valid(
            value,
            &Country::new(CountryOptions {
                alpha3: Some(true),
                ..CountryOptions::default()
            }),
        )?;
    }
    Ok(())
}

const INVALID_ALPHA3_COUNTRIES: [&str; 4] = ["foobar", "GB", "ZZZ", "zzz"];

#[test]
fn testInvalidAlpha3Countries() -> Result<(), Error> {
    for value in INVALID_ALPHA3_COUNTRIES {
        assert_invalid(
            value,
            &Country::new(CountryOptions {
                alpha3: Some(true),
                message: Some("myMessage".to_owned()),
                ..CountryOptions::default()
            }),
        )?;
    }
    Ok(())
}

#[test]
fn testInvalidAlpha3CountryNamed() -> Result<(), Error> {
    assert_invalid(
        "DE",
        &Country::new(CountryOptions {
            alpha3: Some(true),
            message: Some("myMessage".to_owned()),
            ..CountryOptions::default()
        }),
    )
}

/// `\Locale::setDefault(...)` first in PHP; `exists()` does not read the
/// default locale, so the answer is the same.
#[test]
fn testValidateUsingCountrySpecificLocale() -> Result<(), Error> {
    assert_valid("GB", &Country::new(CountryOptions::default()))
}
