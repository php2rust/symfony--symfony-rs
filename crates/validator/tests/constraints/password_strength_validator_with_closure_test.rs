//! Port of PasswordStrengthValidatorWithClosureTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/PasswordStrengthValidatorWithClosureTest.php

use std::sync::Arc;

use php2rs_rustfony_validator::constraints::password_strength::{
    PasswordStrength, PasswordStrengthValidator,
};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use super::password_strength_validator_test_case::{Password, the_password_is_weak, valid_values};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| {
        Arc::new(PasswordStrengthValidator::new(Some(Arc::new(
            |value: &[u8]| {
                let length = value.len();

                match length {
                    0..6 => PasswordStrength::STRENGTH_VERY_WEAK,
                    6..10 => PasswordStrength::STRENGTH_WEAK,
                    10..15 => PasswordStrength::STRENGTH_MEDIUM,
                    15..20 => PasswordStrength::STRENGTH_STRONG,
                    _ => PasswordStrength::STRENGTH_VERY_STRONG,
                }
            },
        ))))
    })
}

const VALID_VALUES: [(Password, i64); 4] = [
    (Password::String("az34tyu"), PasswordStrength::STRENGTH_WEAK),
    (
        Password::String("A med1um one"),
        PasswordStrength::STRENGTH_MEDIUM,
    ),
    (
        Password::String("a str0ng3r one doh"),
        PasswordStrength::STRENGTH_STRONG,
    ),
    (
        Password::Stringable("HeloW0rld"),
        PasswordStrength::STRENGTH_WEAK,
    ),
];

#[test]
fn testValidValues() -> Result<(), Error> {
    valid_values(test_case, &VALID_VALUES)
}

#[test]
fn testThePasswordIsWeak() -> Result<(), Error> {
    the_password_is_weak(test_case, ["1", "2", "1"])
}
