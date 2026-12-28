//! Port of PasswordStrengthTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/PasswordStrengthTest.php

use php2rs_rustfony_validator::constraints::password_strength::{
    PasswordStrength, PasswordStrengthOptions,
};
use php2rs_rustfony_validator::exception::{Class, Error};

fn with_min_score(min_score: i64) -> Result<PasswordStrength, Error> {
    PasswordStrength::new(PasswordStrengthOptions {
        min_score: Some(min_score),
        ..PasswordStrengthOptions::default()
    })
}

fn assert_invalid_score(result: Result<PasswordStrength, Error>) {
    let error = result.err();
    assert!(
        matches!(&error, Some(e) if matches!(e.class, Class::ConstraintDefinition)
            && e.message == "The parameter \"minScore\" of the \"Symfony\\Component\\Validator\\Constraints\\PasswordStrength\" constraint must be an integer between 1 and 4."),
        "{error:?}"
    );
}

#[test]
fn testConstructor() -> Result<(), Error> {
    let constraint = PasswordStrength::new(PasswordStrengthOptions::default())?;
    assert_eq!(constraint.min_score, 2);
    Ok(())
}

#[test]
fn testConstructorWithParameters() -> Result<(), Error> {
    let constraint = PasswordStrength::new(PasswordStrengthOptions {
        min_score: Some(PasswordStrength::STRENGTH_STRONG),
        message: Some("This password should be strong.".to_owned()),
        ..PasswordStrengthOptions::default()
    })?;

    assert_eq!(constraint.min_score, PasswordStrength::STRENGTH_STRONG);
    assert_eq!(constraint.message, "This password should be strong.");
    Ok(())
}

#[test]
fn testInvalidScoreOfZero() {
    assert_invalid_score(with_min_score(PasswordStrength::STRENGTH_VERY_WEAK));
}

#[test]
fn testInvalidScoreOfFive() {
    assert_invalid_score(with_min_score(5));
}
