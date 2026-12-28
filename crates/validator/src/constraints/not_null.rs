//! Port of Symfony\Component\Validator\Constraints\NotNull.php and
//! NotNullValidator.php: a violation when a value is null.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/NotNull.php Constraints/NotNullValidator.php

use php2rs_compatibility_tools::value::Value;

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `NotNull`.
    NotNull,
    "NotNull",
    "This value should not be null.",
    [(IS_NULL_ERROR, "ad32d13f-c3d4-423b-909a-857b961eb720")]
);

/// `NotNullValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NotNullValidator;

impl ConstraintValidatorInterface for NotNullValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<NotNull>(constraint)?;
        if value.is_null() {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(value, Format::NONE))
                .set_code(NotNull::IS_NULL_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
