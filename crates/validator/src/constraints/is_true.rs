//! Port of Symfony\Component\Validator\Constraints\IsTrue.php and
//! IsTrueValidator.php: a violation when a value is not `null`, `true`, `1` or `'1'`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/IsTrue.php Constraints/IsTrueValidator.php

use php2rs_compatibility_tools::value::Value;

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `IsTrue`.
    IsTrue,
    "IsTrue",
    "This value should be true.",
    [(NOT_TRUE_ERROR, "2beabf1c-54c0-4882-a928-05249b26e23b")]
);

/// `IsTrueValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IsTrueValidator;

impl ConstraintValidatorInterface for IsTrueValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<IsTrue>(constraint)?;
        if !(value.is_null()
            || matches!(value, Value::Bool(true) | Value::Int(1))
            || matches!(value, Value::String(s) if s.as_bytes() == b"1"))
        {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(value, Format::NONE))
                .set_code(IsTrue::NOT_TRUE_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
