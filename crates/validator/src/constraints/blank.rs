//! Port of Symfony\Component\Validator\Constraints\Blank.php and
//! BlankValidator.php: a violation when a value is neither `''` nor null.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Blank.php Constraints/BlankValidator.php

use php2rs_compatibility_tools::value::Value;

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `Blank`.
    Blank,
    "Blank",
    "This value should be blank.",
    [(NOT_BLANK_ERROR, "183ad2de-533d-4796-a439-6d3c3852b549")]
);

/// `BlankValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct BlankValidator;

impl ConstraintValidatorInterface for BlankValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Blank>(constraint)?;
        if !(value.is_null() || matches!(value, Value::String(s) if s.is_empty())) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(value, Format::NONE))
                .set_code(Blank::NOT_BLANK_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
