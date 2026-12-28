//! Port of Symfony\Component\Validator\Constraints\DateTime.php and
//! DateTimeValidator.php: a string that php-date's
//! `DateTimeImmutable::createFromFormat()` reads in the given format
//! without errors or warnings.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/DateTime.php Constraints/DateTimeValidator.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, FormatError, LastErrors};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// `DateTime`.
#[derive(Debug, Clone, PartialEq)]
pub struct DateTime {
    pub base: ConstraintBase,
    pub format: String,
    pub message: String,
}

impl DateTime {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\DateTime";

    pub const INVALID_FORMAT_ERROR: &'static str = "1a9da513-2640-4f84-9b6a-4d99dcddc628";
    pub const INVALID_DATE_ERROR: &'static str = "d52afa47-620d-4d99-9f08-f4d85b36e33c";
    pub const INVALID_TIME_ERROR: &'static str = "5e797c9d-74f7-4098-baa3-94390c447b27";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::INVALID_FORMAT_ERROR, "INVALID_FORMAT_ERROR"),
        (Self::INVALID_DATE_ERROR, "INVALID_DATE_ERROR"),
        (Self::INVALID_TIME_ERROR, "INVALID_TIME_ERROR"),
    ];

    /// `new DateTime($format, $message, $groups, $payload)`.
    pub fn new(format: Option<String>, message: Option<String>, common: Common) -> Self {
        Self {
            base: ConstraintBase::new(common.groups, common.payload),
            format: format.unwrap_or_else(|| "Y-m-d H:i:s".to_owned()),
            message: message.unwrap_or_else(|| "This value is not a valid datetime.".to_owned()),
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("format", Value::from(self.format.as_str()));
        properties.insert("message", Value::from(self.message.as_str()));
        properties
    }
}

impl Default for DateTime {
    fn default() -> Self {
        Self::new(None, None, Common::default())
    }
}

impl ClassName for DateTime {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(DateTime {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `DateTimeValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DateTimeValidator;

/// `DateTimeImmutable::getLastErrors() ?: ['error_count' => 0, 'warnings'
/// => []]` after `createFromFormat($format, $value)`.
fn last_errors(format: &str, value: &str) -> Result<LastErrors, Error> {
    match DateTimeImmutable::create_from_format_with_errors(format, value, None) {
        Ok((_, warnings)) => Ok(warnings),
        Err(FormatError::Failed(errors)) => Ok(errors),
        // a format or text php-date does not read
        Err(FormatError::Date(error)) => {
            Err(Error::php(Thrown::new("Unsupported", error.to_string(), 0)))
        }
    }
}

impl ConstraintValidatorInterface for DateTimeValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<DateTime>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        let text = value.to_string_lossy();

        let mut add = |code: &'static str| -> Result<(), Error> {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value.clone()), Format::NONE),
                )
                .set_parameter(
                    "{{ format }}",
                    format_value(&Value::from(constraint.format.as_str()), Format::NONE),
                )
                .set_code(code)
                .add_violation()
        };

        // createFromFormat() refuses NUL bytes with a ValueError
        if value.as_bytes().contains(&0) {
            return add(DateTime::INVALID_FORMAT_ERROR);
        }

        let errors = last_errors(&constraint.format, &text)?;

        if errors.error_count > 0 {
            return add(DateTime::INVALID_FORMAT_ERROR);
        }

        let trailing_allowed = constraint.format.ends_with('+');
        for warning in errors.warnings.values() {
            if trailing_allowed && warning == "Trailing data" {
                continue;
            }
            match warning.as_str() {
                "The parsed date was invalid" => add(DateTime::INVALID_DATE_ERROR)?,
                "The parsed time was invalid" => add(DateTime::INVALID_TIME_ERROR)?,
                _ => add(DateTime::INVALID_FORMAT_ERROR)?,
            }
        }
        Ok(())
    }
}
