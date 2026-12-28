//! Port of CurrencyValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CurrencyValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::currency::{Currency, CurrencyValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CurrencyValidator))
}

fn assert_valid(value: &str, constraint: &Currency) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.assert_no_violation();
    Ok(())
}

fn assert_invalid(value: &str, constraint: &Currency) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(value), constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
        .set_code(Currency::NO_SUCH_CURRENCY_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Currency::default_constraint())?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &Currency::default_constraint())?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Currency::default_constraint(),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

const VALID_CURRENCIES: [&str; 5] = ["EUR", "USD", "SIT", "AUD", "CAD"];

#[test]
fn testValidCurrencies() -> Result<(), Error> {
    for value in VALID_CURRENCIES {
        assert_valid(value, &Currency::default_constraint())?;
    }
    Ok(())
}

/// `\Locale::setDefault(...)` first in PHP; `exists()` does not read the
/// default locale, so the answer is the same.
#[test]
fn testValidCurrenciesWithCountrySpecificLocale() -> Result<(), Error> {
    for value in VALID_CURRENCIES {
        assert_valid(value, &Currency::default_constraint())?;
    }
    Ok(())
}

const INVALID_CURRENCIES: [&str; 2] = ["EN", "foobar"];

#[test]
fn testInvalidCurrencies() -> Result<(), Error> {
    for value in INVALID_CURRENCIES {
        assert_invalid(value, &Currency::new(Some("myMessage"), Common::default()))?;
    }
    Ok(())
}

#[test]
fn testInvalidCurrenciesNamed() -> Result<(), Error> {
    for value in INVALID_CURRENCIES {
        assert_invalid(value, &Currency::new(Some("myMessage"), Common::default()))?;
    }
    Ok(())
}
