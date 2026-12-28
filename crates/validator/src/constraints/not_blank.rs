//! Port of Symfony\Component\Validator\Constraints\NotBlank.php and
//! NotBlankValidator.php: a violation for `false` and for empty values
//! other than `'0'` (after the normalizer for strings).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/NotBlank.php Constraints/NotBlankValidator.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, Normalizer, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// `NotBlank`.
#[derive(Debug, Clone, PartialEq)]
pub struct NotBlank {
    pub base: ConstraintBase,
    pub message: String,
    pub allow_null: bool,
    pub normalizer: Option<Normalizer>,
}

/// The named arguments of `new NotBlank(...)`.
#[derive(Debug, Clone, Default)]
pub struct NotBlankOptions {
    pub message: Option<String>,
    pub allow_null: Option<bool>,
    pub normalizer: Option<Normalizer>,
    pub common: Common,
}

impl NotBlank {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\NotBlank";
    pub const IS_BLANK_ERROR: &'static str = "c1051bb4-d103-4f74-8988-acbcafc7fdc3";
    /// `ERROR_NAMES`.
    pub const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::IS_BLANK_ERROR, "IS_BLANK_ERROR")];

    pub fn new(options: NotBlankOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value should not be blank.".to_owned()),
            allow_null: options.allow_null.unwrap_or(false),
            normalizer: options.normalizer,
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("allowNull", Value::Bool(self.allow_null));
        properties.insert("normalizer", Normalizer::to_value(self.normalizer.as_ref()));
        properties
    }
}

impl ClassName for NotBlank {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(NotBlank {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `NotBlankValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NotBlankValidator;

impl ConstraintValidatorInterface for NotBlankValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<NotBlank>(constraint)?;
        if constraint.allow_null && value.is_null() {
            return Ok(());
        }
        let value = match (value, &constraint.normalizer) {
            (Value::String(s), Some(normalizer)) => normalizer.call(s)?,
            _ => value.clone(),
        };
        let blank = matches!(value, Value::Bool(false))
            || (!value.is_truthy() && !loose_equals(&value, &Value::from("0")));
        if blank {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ value }}", format_value(&value, Format::NONE))
                .set_code(NotBlank::IS_BLANK_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
