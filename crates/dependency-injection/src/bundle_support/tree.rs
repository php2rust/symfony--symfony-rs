//! The PHP array operations the configuration tree's closures use, on
//! [`Value`]s: `isset()`, `$a[$k] = $v`, `$a[] = $v`, `count()`,
//! `array_merge_recursive()`, and the errors PHP throws for them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_config::{Class, Error};

/// `$value[$key]` read for `isset()` and `??`: an array's element; a
/// string has none at a non-numeric offset, which is all the tree asks.
pub fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_array().and_then(|a| a.get(&Key::from(key)))
}

/// `$value[$index]` read for `isset()` and `??`.
pub fn get_index(value: &Value, index: i64) -> Option<&Value> {
    value.as_array().and_then(|a| a.get(&Key::Int(index)))
}

/// `isset($value[$key])`.
pub fn isset(value: &Value, key: &str) -> bool {
    get(value, key).is_some_and(|v| !v.is_null())
}

/// `isset($value[$k1][$k2]...)`.
pub fn isset_path(value: &Value, keys: &[&str]) -> bool {
    let mut current = value;
    for key in keys {
        match get(current, key) {
            Some(v) => current = v,
            None => return false,
        }
    }
    !current.is_null()
}

/// `\array_key_exists($key, $array)`.
pub fn key_exists(array: &PhpArray, key: &str) -> bool {
    array.contains_key(&Key::from(key))
}

/// `$array[$key] ?? null` of an array.
pub fn at(array: &PhpArray, key: &str) -> Value {
    array.get(&Key::from(key)).cloned().unwrap_or_default()
}

/// The key `$array[$value]` uses; an array or an object is PHP's
/// `TypeError`.
pub fn offset(value: &Value) -> Result<Key, Error> {
    Key::from_value(value).ok_or_else(|| {
        Error::new(
            Class::TypeError,
            format!(
                "Cannot access offset of type {} on array",
                symfony_config::php::error_type_name(value)
            ),
        )
    })
}

/// `$array[] = $value`.
pub fn push(array: &mut PhpArray, value: Value) -> Result<(), Error> {
    array.push(value).map(|_| ()).map_err(|_| {
        Error::new(
            Class::Error,
            "Cannot add element to the array as the next element is already occupied",
        )
    })
}

/// `count($value)` of an array; PHP's `TypeError` otherwise.
pub fn count(value: &Value) -> Result<usize, Error> {
    match value {
        Value::Array(a) => Ok(a.len()),
        other => Err(Error::new(
            Class::TypeError,
            format!(
                "count(): Argument #1 ($value) must be of type Countable|array, {} given",
                symfony_config::php::error_type_name(other)
            ),
        )),
    }
}

/// `$function(): Argument #1 ($array) must be of type array` for a
/// value that is not one.
pub fn array_argument<'a>(function: &str, value: &'a Value) -> Result<&'a PhpArray, Error> {
    value.as_array().ok_or_else(|| {
        Error::new(
            Class::TypeError,
            format!(
                "{function}(): Argument #1 ($array) must be of type array, {} given",
                symfony_config::php::error_type_name(value)
            ),
        )
    })
}

/// The array a write `$value[...] = ...` works on: `null` becomes one,
/// `false` too (with PHP's deprecation); a string or another scalar is
/// PHP's error.
pub fn writable(value: &mut Value) -> Result<&mut PhpArray, Error> {
    match value {
        Value::Null => *value = Value::Array(PhpArray::new()),
        Value::Bool(false) => {
            symfony_deprecation_contracts::trigger_deprecation(
                b"",
                b"",
                b"Automatic conversion of false to array is deprecated",
            );
            *value = Value::Array(PhpArray::new());
        }
        Value::String(_) => {
            return Err(Error::new(
                Class::TypeError,
                "Cannot access offset of type string on string",
            ));
        }
        Value::Array(_) => {}
        _ => {
            return Err(Error::new(
                Class::Error,
                "Cannot use a scalar value as an array",
            ));
        }
    }
    match value {
        Value::Array(a) => Ok(a),
        _ => Err(Error::new(
            Class::Error,
            "Cannot use a scalar value as an array",
        )),
    }
}

/// `array_values($array)`.
pub fn values(array: &PhpArray) -> PhpArray {
    PhpArray::list(array.values().cloned())
}

/// `array_merge_recursive($dest, $src)` into `dest`: string keys merge
/// (an existing value becomes an array, an array source merges into it
/// and any other value is appended), int keys are appended.
pub fn merge_recursive(dest: &mut PhpArray, src: &PhpArray) -> Result<(), Error> {
    for (key, value) in src.iter() {
        match key {
            Key::Str(_) if dest.contains_key(key) => {
                let Some(existing) = dest.get_mut(key) else {
                    continue;
                };
                let target = match std::mem::take(existing) {
                    Value::Array(a) => a,
                    Value::Null => PhpArray::new(),
                    other => PhpArray::list([other]),
                };
                *existing = Value::Array(target);
                let Value::Array(target) = existing else {
                    continue;
                };
                match value {
                    Value::Array(inner) => merge_recursive(target, inner)?,
                    other => push(target, other.clone())?,
                }
            }
            Key::Str(_) => dest.insert(key.clone(), value.clone()),
            Key::Int(_) => push(dest, value.clone())?,
        }
    }
    Ok(())
}

/// `[$key => $value, ...]`.
pub fn assoc<const N: usize>(pairs: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(key, value);
    }
    array
}

/// `['a', 'b', ...]` as a value.
pub fn strings(items: &[&str]) -> Value {
    Value::Array(PhpArray::list(items.iter().map(|s| Value::from(*s))))
}

/// `(string) $value` for a message or a key, as PHP converts a scalar.
pub fn text(value: &Value) -> Vec<u8> {
    symfony_config::php::to_bytes(value)
}

/// `$value instanceof \BackedEnum ? $value->value : null`.
pub fn backed_value(value: &Value) -> Option<Value> {
    value
        .as_object()
        .and_then(|o| o.downcast_ref::<php2rs_compatibility_tools::value::object::EnumCase>())
        .and_then(|c| c.value().cloned())
}

/// `\InvalidArgumentException`.
pub fn invalid_argument(message: impl Into<Vec<u8>>) -> Error {
    Error::new(Class::InvalidArgument, message)
}

/// Config's `InvalidConfigurationException`.
pub fn invalid_configuration(message: impl Into<Vec<u8>>) -> Error {
    Error::new(Class::InvalidConfiguration, message)
}
