//! The test methods PasswordStrengthValidatorTest.php and
//! PasswordStrengthValidatorWithClosureTest.php share: each runs over its
//! own provider values and validator.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_rustfony_validator::constraints::password_strength::{
    PasswordStrength, PasswordStrengthOptions,
};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

/// A provider value: a string, or `new StringableValue($string)`.
#[derive(Clone, Copy)]
pub enum Password {
    String(&'static str),
    Stringable(&'static str),
}

impl Password {
    fn value(self) -> Value {
        match self {
            Self::String(s) => Value::from(s),
            Self::Stringable(s) => Value::new_object(StringableObject::new(
                "Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\StringableValue",
                s,
            )),
        }
    }
}

fn with(min_score: Option<i64>, message: Option<&str>) -> Result<PasswordStrength, Error> {
    PasswordStrength::new(PasswordStrengthOptions {
        min_score,
        message: message.map(str::to_owned),
        ..PasswordStrengthOptions::default()
    })
}

/// `testValidValues($value, $expectedStrength)` for each provider value.
pub fn valid_values(
    test_case: fn() -> ConstraintValidatorTestCase,
    values: &[(Password, i64)],
) -> Result<(), Error> {
    for &(value, expected_strength) in values {
        let mut test = test_case();
        test.validate(&value.value(), &with(Some(expected_strength), None)?)?;

        test.assert_no_violation();

        if PasswordStrength::STRENGTH_VERY_STRONG == expected_strength {
            continue;
        }

        let mut test = test_case();
        test.validate(&value.value(), &with(Some(expected_strength + 1), None)?)?;

        test.build_violation("The password strength is too low. Please use a stronger password.")
            .set_code(PasswordStrength::PASSWORD_STRENGTH_ERROR)
            .set_parameter("{{ strength }}", expected_strength)
            .assert_raised();
    }
    Ok(())
}

/// `testThePasswordIsWeak(...)` over `provideInvalidConstraints()`, whose
/// strengths are `strengths` (the default constraint, `minScore:
/// STRENGTH_VERY_STRONG`, a custom message).
pub fn the_password_is_weak(
    test_case: fn() -> ConstraintValidatorTestCase,
    strengths: [&str; 3],
) -> Result<(), Error> {
    let default_message = "The password strength is too low. Please use a stronger password.";
    let cases = [
        (with(None, None)?, "password", default_message, strengths[0]),
        (
            with(Some(PasswordStrength::STRENGTH_VERY_STRONG), None)?,
            "Good password?",
            default_message,
            strengths[1],
        ),
        (
            with(None, Some("This password should be strong."))?,
            "password",
            "This password should be strong.",
            strengths[2],
        ),
    ];
    for (constraint, password, expected_message, strength) in cases {
        let mut test = test_case();
        test.validate(&Value::from(password), &constraint)?;

        let mut parameters = php2rs_compatibility_tools::value::PhpArray::new();
        parameters.insert("{{ strength }}", Value::from(strength));
        test.build_violation(expected_message)
            .set_code(PasswordStrength::PASSWORD_STRENGTH_ERROR)
            .set_parameters(parameters)
            .assert_raised();
    }
    Ok(())
}
