//! PHP's coercive typing mode for the parameters of the methods.
//!
//! What a scalar parameter accepts and how it converts, and the `TypeError`
//! and `ArgumentCountError` texts, without the ", called in <file> on line
//! <n>" part that the calls have no counterpart for.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Thrown, Value, numeric, ops};

/// `TypeError`: `{function}(): Argument #{position} ($name) must be of
/// type {ty}, {given} given`; a variadic argument has no name in the
/// text.
pub fn type_error(
    function: &str,
    position: usize,
    name: Option<&str>,
    ty: &str,
    given: &Value,
) -> Thrown {
    let name = name.map_or_else(String::new, |n| format!(" (${n})"));
    Thrown::new(
        "TypeError",
        format!(
            "{function}(): Argument #{position}{name} must be of type {ty}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// `ArgumentCountError`: `Too few arguments to function {function}(), {n}
/// passed and {at least|exactly} {required} expected`.
pub fn too_few(function: &str, passed: usize, required: usize, exactly: bool) -> Thrown {
    let bound = if exactly { "exactly" } else { "at least" };
    Thrown::new(
        "ArgumentCountError",
        format!(
            "Too few arguments to function {function}(), {passed} passed and {bound} {required} expected"
        ),
        0,
    )
}

/// A `string` parameter: strings, the other scalars converted, and
/// `Stringable` objects; `None` for any other value (`null` too).
pub fn string(value: &Value) -> Option<Vec<u8>> {
    match value {
        Value::String(s) => Some(s.as_bytes().to_vec()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            value.to_php_string().map(|s| s.as_bytes().to_vec())
        }
        Value::Object(o) => o.to_php_string().map(|s| s.as_bytes().to_vec()),
        Value::Null | Value::Array(_) | Value::Resource(_) => None,
    }
}

/// An `int` parameter: ints, bools, floats in the int range (a fraction
/// is cut off, which PHP 8.1+ deprecates) and numeric strings; `None` for
/// any other value (`null`, a leading-numeric string, `NAN`).
#[expect(
    clippy::cast_possible_truncation,
    reason = "PHP's float to int conversion of a float in the int range"
)]
pub fn int(value: &Value) -> Option<i64> {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0; // 2^63
    match value {
        Value::Int(i) => Some(*i),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Float(f) if f.is_finite() && (-LIMIT..LIMIT).contains(f) => Some(f.trunc() as i64),
        Value::String(s) => numeric::int_argument(s.as_bytes()),
        _ => None,
    }
}

/// A `bool` parameter: bools, and the other scalars by PHP's truth rules;
/// `None` for any other value (`null` too).
pub fn bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
            Some(value.is_truthy())
        }
        _ => None,
    }
}

/// `(string) $value`: an array is `"Array"` (with PHP's warning, which
/// this does not print), an object needs `__toString()`.
pub fn cast(value: &Value) -> Result<Vec<u8>, Thrown> {
    ops::to_string(value).map(|s| s.as_bytes().to_vec())
}

/// `foreach ($value as $v)` over an array or a `Traversable` object: the
/// values; `None` for any other value.
pub fn values(value: &Value) -> Option<Result<Vec<Value>, Thrown>> {
    match value {
        Value::Array(a) => Some(Ok(a.values().cloned().collect())),
        Value::Object(o) => o
            .traverse()
            .map(|pairs| pairs.map(|p| p.into_iter().map(|(_, v)| v).collect())),
        _ => None,
    }
}
