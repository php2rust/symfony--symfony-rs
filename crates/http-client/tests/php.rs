//! PHP values for the tests: arrays written as Rust literals.
//!
//! Upstream: none

use php_value::{Key, PhpArray, PhpString, Value};

/// A PHP string.
pub fn s(text: impl AsRef<[u8]>) -> Value {
    Value::String(PhpString::from(text.as_ref()))
}

/// An array with these keys and values, in order.
pub fn assoc<K: Into<Key>, const N: usize>(entries: [(K, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in entries {
        array.insert(k, v);
    }
    array
}

/// A list.
pub fn list<const N: usize>(values: [Value; N]) -> PhpArray {
    PhpArray::list(values)
}

/// The strings of a list, as text.
pub fn strings(value: &Value) -> Vec<String> {
    match value {
        Value::Array(array) => array
            .values()
            .map(|v| v.as_string().map_or_else(String::new, ToString::to_string))
            .collect(),
        other => panic!("not an array: {}", other.debug_type()),
    }
}

/// `$array[$name]`.
pub fn at<'a>(array: &'a PhpArray, name: &str) -> &'a Value {
    array
        .get(&Key::from(name))
        .unwrap_or_else(|| panic!("no key {name}"))
}
