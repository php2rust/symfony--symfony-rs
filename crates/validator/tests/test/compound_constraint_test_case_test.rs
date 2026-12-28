//! Port of CompoundConstraintTestCaseTest.php.
//!
//! Upstream: symfony/validator Tests/Test/CompoundConstraintTestCaseTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::length::{Length, LengthOptions};
use php2rs_rustfony_validator::constraints::not_blank::{NotBlank, NotBlankOptions};
use php2rs_rustfony_validator::constraints::regex::{Regex, RegexOptions};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::compound_constraint_test_case::{
    CompoundConstraintTestCase, Failure,
};

use crate::common::shared;
use crate::fixtures::dummy_compound_constraint;

fn test_case() -> CompoundConstraintTestCase {
    CompoundConstraintTestCase::new(dummy_compound_constraint)
}

fn length(max: i64) -> Result<ConstraintRef, Error> {
    Ok(shared(Length::new(LengthOptions {
        max: Some(max),
        ..LengthOptions::default()
    })?))
}

fn regex(pattern: &str) -> Result<ConstraintRef, Error> {
    Ok(shared(Regex::new(RegexOptions {
        pattern: Some(pattern.to_owned()),
        ..RegexOptions::default()
    })?))
}

/// `expectException(ExpectationFailedException::class)` and
/// `expectExceptionMessage($message)`.
fn assert_expectation_failed(result: Result<(), Failure>, message: &str) {
    match result {
        Err(Failure::ExpectationFailed(actual)) => {
            assert!(
                actual.contains(message),
                "{actual:?} does not contain {message:?}"
            );
        }
        other => panic!("expected an ExpectationFailedException, got {other:?}"),
    }
}

#[test]
fn testAssertNoViolation() -> Result<(), Error> {
    let mut test = test_case();
    test.validate_value(Value::from("ab1"))?;

    test.assert_no_violation();
    test.assert_violations_count(0);
    Ok(())
}

#[test]
fn testAssertIsRaisedByCompound() -> Result<(), Failure> {
    let mut test = test_case();
    test.validate_value(Value::from(""))?;

    test.assert_violations_raised_by_compound(&[shared(
        NotBlank::new(NotBlankOptions::default()),
    )])?;
    test.assert_violations_count(1);
    Ok(())
}

#[test]
fn testMultipleAssertAreRaisedByCompound() -> Result<(), Failure> {
    let mut test = test_case();
    test.validate_value(Value::from("1245"))?;

    test.assert_violations_raised_by_compound(&[length(3)?, regex("/[a-z]+/")?])?;
    test.assert_violations_count(2);
    Ok(())
}

#[test]
fn testNoAssertRaisedButExpected() -> Result<(), Error> {
    let mut test = test_case();
    test.validate_value(Value::from("azert"))?;

    assert_expectation_failed(
        test.assert_violations_raised_by_compound(&[length(5)?, regex("/^[A-Z]+$/")?]),
        "Expected violation(s) for constraint(s) Symfony\\Component\\Validator\\Constraints\\Length, Symfony\\Component\\Validator\\Constraints\\Regex to be raised by compound.",
    );
    Ok(())
}

#[test]
fn testAssertRaisedByCompoundIsNotExactlyTheSame() -> Result<(), Error> {
    let mut test = test_case();
    test.validate_value(Value::from("123"))?;

    assert_expectation_failed(
        test.assert_violations_raised_by_compound(&[regex("/^[a-z]+$/")?]),
        "Expected violation(s) for constraint(s) Symfony\\Component\\Validator\\Constraints\\Regex to be raised by compound.",
    );
    Ok(())
}

#[test]
fn testAssertRaisedByCompoundButGotNone() -> Result<(), Error> {
    let mut test = test_case();
    test.validate_value(Value::from("123"))?;

    assert_expectation_failed(
        test.assert_violations_raised_by_compound(&[length(5)?]),
        "Expected at least one violation for constraint(s) \"Symfony\\Component\\Validator\\Constraints\\Length\", got none raised.",
    );
    Ok(())
}
