//! Port of Symfony\Component\Validator\Constraints\Isin.php and
//! IsinValidator.php: an International Securities Identification Number.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Isin.php Constraints/IsinValidator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::luhn::Luhn;
use crate::constraints::regex::preg_match;
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;
use crate::validator::Constraints;

message_constraint!(
    /// `Isin`.
    Isin,
    "Isin",
    "This value is not a valid International Securities Identification Number (ISIN).",
    [
        (INVALID_LENGTH_ERROR, "88738dfc-9ed5-ba1e-aebe-402a2a9bf58e"),
        (
            INVALID_PATTERN_ERROR,
            "3d08ce0-ded9-a93d-9216-17ac21265b65e"
        ),
        (
            INVALID_CHECKSUM_ERROR,
            "32089b-0ee1-93ba-399e-aa232e62f2d29d"
        ),
    ]
);

impl Isin {
    pub const VALIDATION_LENGTH: usize = 12;
    pub const VALIDATION_PATTERN: &'static str = "/[A-Z]{2}[A-Z0-9]{9}[0-9]{1}/";
}

/// `IsinValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IsinValidator;

impl IsinValidator {
    /// `isCorrectChecksum()`: each character as its base-36 value, checked
    /// with the `Luhn` constraint by the context's validator.
    fn is_correct_checksum(input: &[u8], context: &ExecutionContext) -> Result<bool, Error> {
        let number: String = input
            .iter()
            .map(|&char| char::from(char).to_digit(36).unwrap_or(0).to_string())
            .collect();
        let violations = context.get_validator().validate(
            &Value::from(number.as_str()),
            Some(Constraints::List(vec![
                Arc::new(Luhn::default_constraint()),
            ])),
            None,
        )?;
        Ok(violations.count() == 0)
    }
}

impl ConstraintValidatorInterface for IsinValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Isin>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = PhpString::from(
            value
                .to_php_string_or_stringable()
                .unwrap_or_else(|| PhpString::from(""))
                .as_bytes()
                .to_ascii_uppercase(),
        );

        let code = if value.len() != Isin::VALIDATION_LENGTH {
            Some(Isin::INVALID_LENGTH_ERROR)
        } else if preg_match(Isin::VALIDATION_PATTERN, value.as_bytes())? != Some(true) {
            Some(Isin::INVALID_PATTERN_ERROR)
        } else if !Self::is_correct_checksum(value.as_bytes(), context)? {
            Some(Isin::INVALID_CHECKSUM_ERROR)
        } else {
            None
        };

        if let Some(code) = code {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value), Format::NONE),
                )
                .set_code(code)
                .add_violation()?;
        }
        Ok(())
    }
}
