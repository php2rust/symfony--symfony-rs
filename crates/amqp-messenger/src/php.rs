//! The PHP built-ins the transport calls on its option arrays.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_INT, filter_var,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

/// `$array[$key] ?? null`.
pub fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array
        .get(&Key::from(key))
        .filter(|v| !matches!(v, Value::Null))
}

/// `isset($array[$key])`.
pub fn is_set(array: &PhpArray, key: &str) -> bool {
    get(array, key).is_some()
}

/// `$array[$key]` as an array, `None` when it is not one.
pub fn get_array<'a>(array: &'a PhpArray, key: &str) -> Option<&'a PhpArray> {
    match get(array, key) {
        Some(Value::Array(a)) => Some(a),
        _ => None,
    }
}

/// `(string) $value`.
pub fn string_of(value: &Value) -> PhpString {
    php2rs_compatibility_tools::value::ops::to_string(value).unwrap_or_default()
}

/// `(string) $value` as UTF-8 text.
pub fn text_of(value: &Value) -> String {
    string_of(value).to_string_lossy().into_owned()
}

/// `filter_var($value, FILTER_VALIDATE_BOOL, FILTER_NULL_ON_FAILURE)`.
pub fn validate_bool(value: &Value) -> Option<bool> {
    match filter_var(
        value,
        FILTER_VALIDATE_BOOL,
        &Value::Int(FILTER_NULL_ON_FAILURE),
    ) {
        Ok(Value::Bool(b)) => Some(b),
        _ => None,
    }
}

/// `filter_var($value, FILTER_VALIDATE_BOOL)`: `false` on failure.
pub fn to_bool(value: &Value) -> bool {
    validate_bool(value).unwrap_or(false)
}

/// `filter_var($value, FILTER_VALIDATE_INT, FILTER_NULL_ON_FAILURE)`.
pub fn validate_int(value: &Value) -> Option<i64> {
    match filter_var(
        value,
        FILTER_VALIDATE_INT,
        &Value::Int(FILTER_NULL_ON_FAILURE),
    ) {
        Ok(Value::Int(i)) => Some(i),
        _ => None,
    }
}

/// `filter_var($value, FILTER_VALIDATE_FLOAT, FILTER_NULL_ON_FAILURE)`.
/// The compat `filter_var` has no float filter: a float stays, an int
/// widens, `true` is `1.0`, and a string must be a numeric string after
/// trimming.
pub fn validate_float(value: &Value) -> Option<f64> {
    match value {
        Value::Float(f) => Some(*f),
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP widens int to float the same way"
        )]
        Value::Int(i) => Some(*i as f64),
        Value::Bool(true) => Some(1.0),
        Value::String(s) => match php2rs_compatibility_tools::value::numeric::numeric_value(
            s.as_bytes().trim_ascii(),
        )? {
            #[expect(
                clippy::cast_precision_loss,
                reason = "PHP widens int to float the same way"
            )]
            php2rs_compatibility_tools::value::Number::Int(i) => Some(i as f64),
            php2rs_compatibility_tools::value::Number::Float(f) => Some(f),
        },
        _ => None,
    }
}

/// `is_numeric($value)`.
pub fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(s) => php2rs_compatibility_tools::value::numeric::is_numeric(s.as_bytes()),
        _ => false,
    }
}

/// `array_replace_recursive($base, ...$replacements)`.
pub fn array_replace_recursive(base: &PhpArray, replacements: &[&PhpArray]) -> PhpArray {
    let mut out = base.clone();
    for replacement in replacements {
        for (key, value) in replacement.iter() {
            let merged = match (out.get(key), value) {
                (Some(Value::Array(current)), Value::Array(new)) => {
                    Value::Array(array_replace_recursive(current, &[new]))
                }
                _ => value.clone(),
            };
            out.insert(key.clone(), merged);
        }
    }
    out
}

/// `array_merge($a, $b)`.
pub fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (k, v) in a.iter().chain(b.iter()) {
        match k {
            Key::Int(_) => {
                let _ = out.push(v.clone());
            }
            Key::Str(_) => out.insert(k.clone(), v.clone()),
        }
    }
    out
}

/// A key as the string `array_keys()` gives to `implode()`.
pub fn key_text(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `time()`: php-value's clock, which a `time-sensitive` test mocks.
pub fn time() -> i64 {
    php2rs_compatibility_tools::value::clock::time()
}

/// `date('Y-m-d')` in the default time zone.
pub fn today() -> String {
    php2rs_compatibility_tools::value::datetime::DateTimeImmutable::from_timestamp(
        time(),
        0,
        php2rs_compatibility_tools::value::datetime::date_default_timezone_get(),
    )
    .format("Y-m-d")
}
