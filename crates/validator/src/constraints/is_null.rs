//! Port of Symfony\Component\Validator\Constraints\IsNull.php and
//! IsNullValidator.php: a violation when a value is not null.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/IsNull.php Constraints/IsNullValidator.php

use php2rs_compatibility_tools::value::Value;

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `IsNull`.
    IsNull,
    "IsNull",
    "This value should be null.",
    [(NOT_NULL_ERROR, "60d2f30b-8cfa-4372-b155-9656634de120")]
);

/// `IsNullValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct IsNullValidator;

impl ConstraintValidatorInterface for IsNullValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<IsNull>(constraint)?;
        if !value.is_null() {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(value, Format::NONE))
                .set_code(IsNull::NOT_NULL_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
