//! PHP's array operations on schemas.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `$schema[$keyword] ?? null`, `None` for `null`.
pub fn non_null<'a>(schema: &'a PhpArray, keyword: &str) -> Option<&'a Value> {
    schema.get(&Key::from(keyword)).filter(|v| !v.is_null())
}

/// `$schema[$keyword]` when it is an array.
pub fn array<'a>(schema: &'a PhpArray, keyword: &str) -> Option<&'a PhpArray> {
    match schema.get(&Key::from(keyword)) {
        Some(Value::Array(array)) => Some(array),
        _ => None,
    }
}

/// `\array_key_exists($keyword, $schema)`.
pub fn has(schema: &PhpArray, keyword: &str) -> bool {
    schema.contains_key(&Key::from(keyword))
}

/// `[...$first, ...$second]`.
pub fn spread(first: &PhpArray, second: &PhpArray) -> PhpArray {
    PhpArray::merge(&[first, second])
}

/// `[...$schema, $keyword => $value]`.
pub fn with(schema: &PhpArray, keyword: &str, value: impl Into<Value>) -> PhpArray {
    let mut schema = spread(schema, &PhpArray::new());
    schema.insert(keyword, value.into());
    schema
}

/// `(array) ($schema['type'] ?? [])`.
pub fn types(schema: &PhpArray) -> Vec<Value> {
    match non_null(schema, "type") {
        None => Vec::new(),
        Some(Value::Array(types)) => types.values().cloned().collect(),
        Some(ty) => vec![ty.clone()],
    }
}

/// `\in_array($type, (array) ($schema['type'] ?? []), true)`.
pub fn has_type(schema: &PhpArray, ty: &str) -> bool {
    types(schema).iter().any(|t| is_text(t, ty))
}

/// `$text === $value`.
pub fn is_text(value: &Value, text: &str) -> bool {
    matches!(value, Value::String(s) if s.as_bytes() == text.as_bytes())
}

/// `\in_array($value, $values, true)`.
pub fn contains<'a>(values: impl IntoIterator<Item = &'a Value>, value: &Value) -> bool {
    values.into_iter().any(|v| v.identical(value))
}

/// A list of strings.
pub fn strings<S: AsRef<str>>(values: impl IntoIterator<Item = S>) -> PhpArray {
    PhpArray::list(values.into_iter().map(|v| Value::from(v.as_ref())))
}

/// `array_values(array_unique($values))` of strings and numbers.
pub fn unique(values: impl IntoIterator<Item = Value>) -> PhpArray {
    let mut seen = std::collections::HashSet::new();
    PhpArray::list(
        values
            .into_iter()
            .filter(|v| seen.insert(v.to_php_string().map(|s| s.as_bytes().to_vec()))),
    )
}

/// A key as text.
pub fn key_text(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}
