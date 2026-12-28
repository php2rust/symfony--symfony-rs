//! Port of Symfony\Component\Validator\ConstraintValidator.php: the
//! validator interface and the helpers that format values for messages.
//!
//! A validator gets the execution context with each call (PHP's
//! `validateInContext()`), instead of keeping it between calls.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ConstraintValidator.php ConstraintValidatorInterface.php

use std::ops;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::intl_format::IntlDateFormatter;
use php2rs_compatibility_tools::value::numeric::float_to_string;
use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpString, Value};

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
    /// `PRETTY_DATE`: a `\DateTimeInterface` as `IntlDateFormatter`
    /// writes it (see [`pretty_date`]).
    pub const PRETTY_DATE: Self = Self(1);
    /// `OBJECT_TO_STRING`: a `\Stringable` object as its string.
    pub const OBJECT_TO_STRING: Self = Self(2);

    const fn has(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }
}

impl ops::BitOr for Format {
    type Output = Self;

    /// `self::OBJECT_TO_STRING | self::PRETTY_DATE`.
    fn bitor(self, flag: Self) -> Self {
        Self(self.0 | flag.0)
    }
}

/// `formatTypeOf($value)`: `get_debug_type($value)`.
pub fn format_type_of(value: &Value) -> String {
    value.debug_type()
}

/// `formatValue($value, $format)`: the value as PHP would write it for a
/// technical reader (`"text"`, `true`, `null`, `array`, `object`, ...).
pub fn format_value(value: &Value, format: Format) -> PhpString {
    if format.has(Format::PRETTY_DATE)
        && let Some(date) = date_of(value)
    {
        return PhpString::from(pretty_date(&date));
    }
    let text: Vec<u8> = match value {
        Value::Object(object) => {
            if let Some(case) = object.downcast_ref::<EnumCase>() {
                case.name().as_bytes().to_vec()
            } else if format.has(Format::OBJECT_TO_STRING)
                && let Some(string) = object.to_php_string()
            {
                // show the client name of an uploaded file, not the path of
                // its temporary file
                client_original_name(value)
                    .unwrap_or(string)
                    .as_bytes()
                    .to_vec()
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

/// `$value->getClientOriginalName()` when `value` is an http-foundation
/// `UploadedFile`.
pub(crate) fn client_original_name(value: &Value) -> Option<PhpString> {
    let Value::Object(object) = value else {
        return None;
    };
    if !object.instance_of("Symfony\\Component\\HttpFoundation\\File\\UploadedFile") {
        return None;
    }
    object
        .call_method("getClientOriginalName", &[])?
        .ok()?
        .to_php_string()
}

/// The `PRETTY_DATE` form of a date: `new
/// \IntlDateFormatter(\Locale::getDefault(), MEDIUM, SHORT, 'UTC')` on the
/// date's wall time (`Mar 20, 2013, 12:00\u{202F}AM` in English). A date or
/// a locale that the formatter does not support has the English form.
pub fn pretty_date(date: &DateTimeImmutable) -> String {
    localized_date(date).unwrap_or_else(|| english_date(date))
}

/// [`pretty_date`] in the default locale.
fn localized_date(date: &DateTimeImmutable) -> Option<String> {
    let wall_time =
        DateTimeImmutable::new(&format!("{} UTC", date.format("Y-m-d H:i:s.u")), None).ok()?;
    let formatter = IntlDateFormatter::new(
        None,
        IntlDateFormatter::MEDIUM,
        IntlDateFormatter::SHORT,
        Some("UTC"),
        None,
        None,
    )
    .ok()?;
    formatter.format_datetime(&wall_time).ok()
}

/// [`pretty_date`] in English, as ICU 72 and later write it.
fn english_date(date: &DateTimeImmutable) -> String {
    let year: i64 = date.format("Y").parse().unwrap_or_default();
    format!(
        "{} {year}, {}\u{202F}{}",
        date.format("M j,"),
        date.format("g:i"),
        date.format("A")
    )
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
