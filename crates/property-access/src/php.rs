//! PHP built-ins the component calls, written from PHP's documented and
//! observed behaviour: `gettype()`, `print_r()` of a list of keys,
//! `rawurlencode()`, the classes of PHP's own throwables.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};

/// `gettype($value)`.
pub fn gettype(value: &Value) -> &'static str {
    match value {
        Value::Null => "NULL",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Resource(_) => "resource",
    }
}

/// `print_r(array_keys($array), true)`.
pub fn print_r_keys(array: &PhpArray) -> String {
    let mut out = String::from("Array\n(\n");
    for (i, key) in array.keys().enumerate() {
        out.push_str("    [");
        out.push_str(&i.to_string());
        out.push_str("] => ");
        out.push_str(&String::from_utf8_lossy(&key.bytes()));
        out.push('\n');
    }
    out.push_str(")\n");
    out
}

/// `rawurlencode($string)`.
pub fn rawurlencode(string: &str) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(
        string.as_bytes(),
    ))
    .into_owned()
}

/// A PHP throwable's class with its parents and interfaces, for
/// `instanceof`: the built-in error and exception classes, or the class
/// alone for any other.
pub fn throwable_ancestry(class: &str) -> Vec<&str> {
    let chain: &[&str] = match class {
        "ArgumentCountError" => &["ArgumentCountError", "TypeError", "Error"],
        "TypeError" => &["TypeError", "Error"],
        "ValueError" => &["ValueError", "Error"],
        "Error" => &["Error"],
        "LogicException" => &["LogicException", "Exception"],
        "RuntimeException" => &["RuntimeException", "Exception"],
        "Exception" => &["Exception"],
        _ => &[],
    };
    let mut classes: Vec<&str> = chain.to_vec();
    if classes.is_empty() {
        classes.push(class);
    }
    classes.push("Throwable");
    classes
}
