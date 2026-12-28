//! Port of PasswordStrengthValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/PasswordStrengthValidatorTest.php

use std::sync::Arc;

use php2rs_rustfony_validator::constraints::password_strength::{
    PasswordStrength, PasswordStrengthValidator,
};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use super::password_strength_validator_test_case::{Password, the_password_is_weak, valid_values};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(PasswordStrengthValidator::default()))
}

const VALID_VALUES: [(Password, i64); 5] = [
    (
        Password::String("How-is-this"),
        PasswordStrength::STRENGTH_WEAK,
    ),
    (
        Password::String("Reasonable-pwd"),
        PasswordStrength::STRENGTH_MEDIUM,
    ),
    (
        Password::String("This 1s a very g00d Pa55word! ;-)"),
        PasswordStrength::STRENGTH_VERY_STRONG,
    ),
    (
        Password::String("pudding-smack-👌🏼-fox-😎"),
        PasswordStrength::STRENGTH_VERY_STRONG,
    ),
    (
        Password::Stringable("How-is-this"),
        PasswordStrength::STRENGTH_WEAK,
    ),
];

#[test]
fn testValidValues() -> Result<(), Error> {
    valid_values(test_case, &VALID_VALUES)
}

#[test]
fn testThePasswordIsWeak() -> Result<(), Error> {
    the_password_is_weak(test_case, ["0", "1", "0"])
}

const PASSWORD_VALUES: [(&str, i64); 4] = [
    ("How-is-this", PasswordStrength::STRENGTH_WEAK),
    ("Reasonable-pwd", PasswordStrength::STRENGTH_MEDIUM),
    (
        "This 1s a very g00d Pa55word! ;-)",
        PasswordStrength::STRENGTH_VERY_STRONG,
    ),
    (
        "pudding-smack-👌🏼-fox-😎",
        PasswordStrength::STRENGTH_VERY_STRONG,
    ),
];

#[test]
fn testStrengthEstimator() {
    for (password, expected_strength) in PASSWORD_VALUES {
        assert_eq!(
            PasswordStrengthValidator::estimate_strength(password.as_bytes()),
            expected_strength,
            "{password}"
        );
    }
}
