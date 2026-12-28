//! Port of IssnValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/IssnValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::issn::{Issn, IssnOptions, IssnValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(IssnValidator))
}

/// `getValidLowerCasedIssn()`.
const VALID_LOWER_CASED_ISSN: [&str; 7] = [
    "2162-321x",
    "2160-200x",
    "1537-453x",
    "1937-710x",
    "0002-922x",
    "1553-345x",
    "1553-619x",
];

/// `getValidNonHyphenatedIssn()`.
const VALID_NON_HYPHENATED_ISSN: [&str; 7] = [
    "2162321X", "01896016", "15744647", "14350645", "07174055", "20905076", "14401592",
];

/// `getFullValidIssn()`.
const FULL_VALID_ISSN: [&str; 8] = [
    "1550-7416",
    "1539-8560",
    "2156-5376",
    "1119-023X",
    "1684-5315",
    "1996-0786",
    "1684-5374",
    "1996-0794",
];

/// `getInvalidIssn()`.
fn invalid_issn() -> [(Value, &'static str); 8] {
    [
        (Value::Int(0), Issn::TOO_SHORT_ERROR),
        (Value::from("1539"), Issn::TOO_SHORT_ERROR),
        (Value::from("2156-537A"), Issn::INVALID_CHARACTERS_ERROR),
        (Value::from("1119-0231"), Issn::CHECKSUM_FAILED_ERROR),
        (Value::from("1684-5312"), Issn::CHECKSUM_FAILED_ERROR),
        (Value::from("1996-0783"), Issn::CHECKSUM_FAILED_ERROR),
        (Value::from("1684-537X"), Issn::CHECKSUM_FAILED_ERROR),
        (Value::from("1996-0795"), Issn::CHECKSUM_FAILED_ERROR),
    ]
}

fn with_message(options: IssnOptions) -> Issn {
    Issn::new(IssnOptions {
        message: Some("myMessage".to_owned()),
        ..options
    })
}

fn assert_invalid(issn: &Value, constraint: &Issn, code: &str) -> Result<(), Error> {
    let mut test = test_case();
    test.validate(issn, constraint)?;
    let string = issn.to_php_string().unwrap_or_default();
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", format!("\"{string}\"").as_str())
        .set_code(code)
        .assert_raised();
    Ok(())
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &Issn::new(IssnOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::from(""), &Issn::new(IssnOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testExpectsStringCompatibleType() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &Issn::new(IssnOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

#[test]
fn testCaseSensitiveIssns() -> Result<(), Error> {
    for issn in VALID_LOWER_CASED_ISSN {
        let constraint = with_message(IssnOptions {
            case_sensitive: Some(true),
            ..IssnOptions::default()
        });
        assert_invalid(&Value::from(issn), &constraint, Issn::INVALID_CASE_ERROR)?;
    }
    Ok(())
}

#[test]
fn testRequireHyphenIssns() -> Result<(), Error> {
    for issn in VALID_NON_HYPHENATED_ISSN {
        let constraint = with_message(IssnOptions {
            require_hyphen: Some(true),
            ..IssnOptions::default()
        });
        assert_invalid(&Value::from(issn), &constraint, Issn::MISSING_HYPHEN_ERROR)?;
    }
    Ok(())
}

#[test]
fn testValidIssn() -> Result<(), Error> {
    for issn in VALID_LOWER_CASED_ISSN
        .into_iter()
        .chain(VALID_NON_HYPHENATED_ISSN)
        .chain(FULL_VALID_ISSN)
    {
        let mut test = test_case();
        test.validate(&Value::from(issn), &Issn::new(IssnOptions::default()))?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testInvalidIssn() -> Result<(), Error> {
    for (issn, code) in invalid_issn() {
        assert_invalid(&issn, &with_message(IssnOptions::default()), code)?;
    }
    Ok(())
}

#[test]
fn testNamedArguments() -> Result<(), Error> {
    let constraint = with_message(IssnOptions {
        case_sensitive: Some(true),
        require_hyphen: Some(true),
        ..IssnOptions::default()
    });
    assert_invalid(
        &Value::from("2162321x"),
        &constraint,
        Issn::MISSING_HYPHEN_ERROR,
    )
}
