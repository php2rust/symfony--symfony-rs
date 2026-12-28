//! Port of Symfony\Component\Validator\Constraints\Json.php and
//! JsonValidator.php: a string that is valid JSON.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Json.php Constraints/JsonValidator.php

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::constraint::Constraint;
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{expect_constraint, message_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

message_constraint!(
    /// `Json`.
    Json,
    "Json",
    "This value should be valid JSON.",
    [(INVALID_JSON_ERROR, "0789c8ad-2d2b-49a4-8356-e2ce63998504")]
);

/// `json_validate($json)`: `json_decode()` at the default depth of 512
/// gives no error.
fn json_validate(json: &[u8]) -> bool {
    decode_assoc(json, 512, false).is_ok()
}

/// `JsonValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonValidator;

impl ConstraintValidatorInterface for JsonValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Json>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        if !json_validate(value.as_bytes()) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(value), Format::NONE),
                )
                .set_code(Json::INVALID_JSON_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
