//! PHP's coercive typing of the arguments a template passes to the
//! bridge's methods (templates are compiled without `strict_types`), and
//! the `TypeError` for an argument of the wrong type.
//!
//! Upstream: none (PHP's argument passing)

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use twig::error::Error;

/// `{method}(): Argument #{position} (${name}) must be of type {type},
/// {given} given`.
pub fn type_error(method: &str, position: usize, name: &str, ty: &str, given: &Value) -> Error {
    Error::exception(
        "TypeError",
        format!(
            "{method}(): Argument #{position} (${name}) must be of type {ty}, {} given",
            given.debug_type()
        ),
    )
}

/// A `string` parameter: scalars and `Stringable` objects become strings.
pub fn string(
    value: &Value,
    method: &str,
    position: usize,
    name: &str,
) -> Result<PhpString, Error> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => value
            .to_php_string()
            .ok_or_else(|| type_error(method, position, name, "string", value)),
        Value::Object(o) if o.is_stringable() => o
            .to_php_string()
            .ok_or_else(|| type_error(method, position, name, "string", value)),
        _ => Err(type_error(method, position, name, "string", value)),
    }
}

/// A `bool` parameter: scalars become booleans.
pub fn bool(value: &Value, method: &str, position: usize, name: &str) -> Result<bool, Error> {
    match value {
        Value::Bool(b) => Ok(*b),
        Value::Int(_) | Value::Float(_) | Value::String(_) => Ok(value.is_truthy()),
        _ => Err(type_error(method, position, name, "bool", value)),
    }
}

/// An `array` parameter.
pub fn array(value: &Value, method: &str, position: usize, name: &str) -> Result<PhpArray, Error> {
    match value {
        Value::Array(a) => Ok(a.clone()),
        _ => Err(type_error(method, position, name, "array", value)),
    }
}

/// An `int` parameter: integers, booleans, and numeric strings and
/// finite floats in range (truncated, as PHP does after its deprecation
/// notice) become integers; anything else is the `TypeError`.
pub fn int(value: &Value, method: &str, position: usize, name: &str) -> Result<i64, Error> {
    let converted = match value {
        Value::Int(i) => Some(*i),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Float(f) => php2rs_compatibility_tools::value::numeric::int_argument(
            php2rs_compatibility_tools::value::numeric::float_to_string(*f).as_bytes(),
        ),
        Value::String(s) => php2rs_compatibility_tools::value::numeric::int_argument(s.as_bytes()),
        _ => None,
    };
    converted.ok_or_else(|| type_error(method, position, name, "int", value))
}
