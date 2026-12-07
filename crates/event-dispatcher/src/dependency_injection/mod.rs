//! The `DependencyInjection` namespace: the compiler passes that register
//! tagged listeners and subscribers on an event dispatcher's definition,
//! and the PHP array functions they use.
//!
//! Upstream: none

mod add_event_aliases_pass;
mod register_listeners_pass;

pub use add_event_aliases_pass::AddEventAliasesPass;
use php_value::array::Key;
use php_value::{PhpArray, Value};
pub use register_listeners_pass::RegisterListenersPass;
use symfony_dependency_injection::{Error, ErrorKind, Result};

fn type_error(message: String) -> Error {
    Error::new(ErrorKind::Other("TypeError".to_string()), message)
}

/// The array a PHP array function's variadic argument must be.
fn as_array_argument(value: &Value, function: &str, position: usize) -> Result<PhpArray> {
    match value {
        Value::Array(a) => Ok(a.clone()),
        v => Err(type_error(format!(
            "{function}(): Argument #{position} must be of type array, {} given",
            v.value_name()
        ))),
    }
}

/// `array_merge($a, $b)`: string keys overwrite in place, integer keys
/// are renumbered after the others.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                let _ = merged.push(value.clone());
            }
            key @ Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}

/// `array_values(array_unique($array))`: the first of the values equal
/// as strings, renumbered.
fn array_unique_values(array: &PhpArray) -> Result<PhpArray> {
    let mut seen: Vec<Vec<u8>> = Vec::new();
    let mut unique = PhpArray::new();
    for value in array.values() {
        let text = match value {
            // "Array to string conversion": compared as "Array".
            Value::Array(_) => b"Array".to_vec(),
            v => match v.to_php_string_or_stringable() {
                Some(s) => s.as_bytes().to_vec(),
                None => {
                    return Err(Error::new(
                        ErrorKind::Other("Error".to_string()),
                        format!(
                            "Object of class {} could not be converted to string",
                            v.debug_type()
                        ),
                    ));
                }
            },
        };
        if !seen.contains(&text) {
            seen.push(text);
            let _ = unique.push(value.clone());
        }
    }
    Ok(unique)
}

/// `array_flip($array)`: values that are not strings or integers are
/// skipped ("Can only flip string and integer values, entry skipped").
fn array_flip(array: &PhpArray) -> PhpArray {
    let mut flipped = PhpArray::new();
    for (key, value) in array.iter() {
        if matches!(value, Value::Int(_) | Value::String(_))
            && let Some(k) = Key::from_value(value)
        {
            flipped.insert(k, Value::from(key.clone()));
        }
    }
    flipped
}

/// `$array[$key]` as `isset()` and `??` read it: `None` for a missing or
/// null entry; an array or object key is a `TypeError`.
fn offset_get<'a>(array: &'a PhpArray, key: &Value) -> Result<Option<&'a Value>> {
    let Some(key) = Key::from_value(key) else {
        return Err(type_error(format!(
            "Cannot access offset of type {} in isset or empty",
            key.debug_type()
        )));
    };
    Ok(array.get(&key).filter(|v| !matches!(v, Value::Null)))
}
