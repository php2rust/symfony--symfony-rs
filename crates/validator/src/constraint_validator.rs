//! Port of Symfony\Component\Validator\ConstraintValidator.php: the
//! validator interface and the helpers that format values for messages.
//!
//! A validator gets the execution context with each call (PHP's
//! `validateInContext()`), instead of keeping it between calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ConstraintValidator.php ConstraintValidatorInterface.php

use php_value::numeric::float_to_string;
use php_value::object::EnumCase;
use php_value::{PhpString, Value};

use crate::constraint::Constraint;
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// `ConstraintValidatorInterface`.
pub trait ConstraintValidatorInterface: Send + Sync {
    /// `validateInContext($value, $constraint, $context)`: checks `value`
    /// and adds the violations to `context`.
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error>;
}

/// The `$format` flags of [`format_value`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Format(pub u8);

impl Format {
    /// No flag.
    pub const NONE: Self = Self(0);
    /// `OBJECT_TO_STRING`: a `\Stringable` object as its string.
    pub const OBJECT_TO_STRING: Self = Self(2);

    const fn has(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }
}

/// `formatTypeOf($value)`: `get_debug_type($value)`.
pub fn format_type_of(value: &Value) -> String {
    value.debug_type()
}

/// `formatValue($value, $format)`: the value as PHP would write it for a
/// technical reader (`"text"`, `true`, `null`, `array`, `object`, ...).
pub fn format_value(value: &Value, format: Format) -> PhpString {
    let text: Vec<u8> = match value {
        Value::Object(object) => {
            if let Some(case) = object.downcast_ref::<EnumCase>() {
                case.name().as_bytes().to_vec()
            } else if format.has(Format::OBJECT_TO_STRING)
                && let Some(string) = object.to_php_string()
            {
                string.as_bytes().to_vec()
            } else {
                b"object".to_vec()
            }
        }
        Value::Array(_) => b"array".to_vec(),
        Value::String(s) => {
            let mut quoted = Vec::with_capacity(s.len() + 2);
            quoted.push(b'"');
            quoted.extend_from_slice(s.as_bytes());
            quoted.push(b'"');
            quoted
        }
        Value::Resource(_) => b"resource".to_vec(),
        Value::Null => b"null".to_vec(),
        Value::Bool(false) => b"false".to_vec(),
        Value::Bool(true) => b"true".to_vec(),
        Value::Float(f) if f.is_nan() => b"NAN".to_vec(),
        Value::Float(f) => float_to_string(*f).into_bytes(),
        Value::Int(i) => i.to_string().into_bytes(),
    };
    PhpString::from(text)
}

/// `formatValues($values, $format)`: each value formatted, joined with
/// `, `.
pub fn format_values<'a>(values: impl IntoIterator<Item = &'a Value>, format: Format) -> PhpString {
    let mut out = Vec::new();
    for (i, value) in values.into_iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(format_value(value, format).as_bytes());
    }
    PhpString::from(out)
}
