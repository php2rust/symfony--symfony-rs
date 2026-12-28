//! Port of IsinValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IsinValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::isin::{Isin, IsinValidator};
use php2rs_rustfony_validator::constraints::luhn::Luhn;
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(IsinValidator))
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Isin::default_constraint())?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &Isin::default_constraint())?;
    test.assert_no_violation();
    Ok(())
}

/// `getValidIsin()`.
const VALID_ISIN: [&str; 10] = [
    "XS2125535901", // Goldman Sachs International
    "DE000HZ8VA77", // UniCredit Bank AG
    "CH0528261156", // Leonteq Securities AG [Guernsey]
    "US0378331005", // Apple, Inc.
    "AU0000XVGZA3", // TREASURY CORP VICTORIA 5 3/4% 2005-2016
    "GB0002634946", // BAE Systems
    "CH0528261099", // Leonteq Securities AG [Guernsey]
    "XS2155672814", // OP Corporate Bank plc
    "XS2155687259", // Orbian Financial Services III, LLC
    "XS2155696672", // Sheffield Receivables Company LLC
];

#[test]
fn testValidIsin() -> Result<(), Error> {
    for isin in VALID_ISIN {
        let mut test = test_case();
        test.validate(&Value::from(isin), &Isin::default_constraint())?;
        test.expect_violations_at(0, &Value::from(isin), &Luhn::default_constraint())?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `getIsinWithInvalidLenghFormat()`.
const INVALID_LENGTH_ISIN: [&str; 11] = [
    "X",
    "XS",
    "XS2",
    "XS21",
    "XS215",
    "XS2155",
    "XS21556",
    "XS215569",
    "XS2155696",
    "XS21556966",
    "XS215569667",
];

#[test]
fn testIsinWithInvalidFormat() -> Result<(), Error> {
    for isin in INVALID_LENGTH_ISIN {
        assert_violation_raised(&mut test_case(), isin, Isin::INVALID_LENGTH_ERROR)?;
    }
    Ok(())
}

/// `getIsinWithInvalidPattern()`.
const INVALID_PATTERN_ISIN: [&str; 4] = [
    "X12155696679",
    "123456789101",
    "XS215569667E",
    "XS215E69667A",
];

#[test]
fn testIsinWithInvalidPattern() -> Result<(), Error> {
    for isin in INVALID_PATTERN_ISIN {
        assert_violation_raised(&mut test_case(), isin, Isin::INVALID_PATTERN_ERROR)?;
    }
    Ok(())
}

/// `getIsinWithValidFormatButIncorrectChecksum()`.
const INCORRECT_CHECKSUM_ISIN: [&str; 7] = [
    "XS2112212144",
    "DE013228VA77",
    "CH0512361156",
    "XS2125660123",
    "XS2012587408",
    "XS2012380102",
    "XS2012239364",
];

#[test]
fn testIsinWithValidFormatButIncorrectChecksum() -> Result<(), Error> {
    for isin in INCORRECT_CHECKSUM_ISIN {
        let mut test = test_case();
        test.expect_violations_at(0, &Value::from(isin), &Luhn::default_constraint())?;
        assert_violation_raised(&mut test, isin, Isin::INVALID_CHECKSUM_ERROR)?;
    }
    Ok(())
}

fn assert_violation_raised(
    test: &mut ConstraintValidatorTestCase,
    isin: &str,
    code: &str,
) -> Result<(), Error> {
    let constraint = Isin::new(Some("myMessage"), Common::default());
    test.validate(&Value::from(isin), &constraint)?;
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{isin}\"").as_str())
        .set_code(code)
        .assert_raised();
    Ok(())
}
