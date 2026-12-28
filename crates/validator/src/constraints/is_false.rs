//! Port of Symfony\Component\Validator\Constraints\IsFalse.php and
//! IsFalseValidator.php: a violation when a value is not `null`, `false`, `0` or `'0'`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/IsFalse.php Constraints/IsFalseValidator.php

use php2rs_compatibility_tools::value::Value;

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `IsFalse`.
    IsFalse,
    "IsFalse",
    "This value should be false.",
    [(NOT_FALSE_ERROR, "d53a91b0-def3-426a-83d7-269da7ab4200")]
);

/// `IsFalseValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IsFalseValidator;

impl ConstraintValidatorInterface for IsFalseValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<IsFalse>(constraint)?;
        if !(value.is_null()
            || matches!(value, Value::Bool(false) | Value::Int(0))
            || matches!(value, Value::String(s) if s.as_bytes() == b"0"))
        {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(value, Format::NONE))
                .set_code(IsFalse::NOT_FALSE_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
