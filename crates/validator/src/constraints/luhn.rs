//! Port of Symfony\Component\Validator\Constraints\Luhn.php and
//! LuhnValidator.php: a number (as a string) passes the Luhn checksum.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Luhn.php Constraints/LuhnValidator.php

use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `Luhn`.
    Luhn,
    "Luhn",
    "Invalid card number.",
    [
        (
            INVALID_CHARACTERS_ERROR,
            "dfad6d23-1b74-4374-929b-5cbb56fc0d9e"
        ),
        (
            CHECKSUM_FAILED_ERROR,
            "4d760774-3f50-4cd5-a6d5-b10a3299d8d3"
        ),
    ]
);

/// The Luhn check sum of a string of digits.
pub(crate) fn check_sum(digits: &[u8]) -> u32 {
    let length = digits.len();
    let mut check_sum = 0;
    for (i, &digit) in digits.iter().enumerate().rev() {
        let digit = u32::from(digit - b'0');
        if (i % 2) ^ (length % 2) == 1 {
            // Starting with the last digit and walking left, add every
            // second digit to the check sum
            check_sum += digit;
        } else {
            // Starting with the second last digit and walking left, double
            // every second digit and add it to the check sum. For doubles
            // greater than 9, sum the individual digits
            check_sum += (2 * digit / 10) + (2 * digit) % 10;
        }
    }
    check_sum
}

/// `LuhnValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LuhnValidator;

impl ConstraintValidatorInterface for LuhnValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Luhn>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        // Work with strings only, because long numbers are represented as
        // floats internally and don't work with strlen()
        let string = match value {
            Value::String(string) => string.clone(),
            Value::Object(object) if object.instance_of("Stringable") => object
                .to_php_string()
                .unwrap_or_else(|| PhpString::from("")),
            _ => return Err(Error::unexpected_value(value, "string")),
        };
        let digits = string.as_bytes();

        if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(string.clone()), Format::NONE),
                )
                .set_code(Luhn::INVALID_CHARACTERS_ERROR)
                .add_violation()?;
            return Ok(());
        }

        let check_sum = check_sum(digits);
        if check_sum == 0 || !check_sum.is_multiple_of(10) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(string.clone()), Format::NONE),
                )
                .set_code(Luhn::CHECKSUM_FAILED_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
