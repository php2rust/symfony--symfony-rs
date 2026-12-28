//! PHP functions the configuration closures call.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

/// PCRE's `\s`: space, `\t`, `\n`, `\v`, `\f`, `\r`.
const fn is_pcre_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// `preg_split('/\s*,\s*/', $v)`: the parts between commas, without the
/// whitespace around each comma.
pub fn split_commas(v: &[u8]) -> Vec<PhpString> {
    let parts: Vec<&[u8]> = v.split(|b| *b == b',').collect();
    let last = parts.len() - 1;
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            let mut part: &[u8] = part;
            if i > 0 {
                while let [first, rest @ ..] = part
                    && is_pcre_space(*first)
                {
                    part = rest;
                }
            }
            if i < last {
                while let [rest @ .., end] = part
                    && is_pcre_space(*end)
                {
                    part = rest;
                }
            }
            PhpString::from(part)
        })
        .collect()
}

/// `preg_split('/\s*,\s*/', $v)` of a string value, as a list.
pub fn split_commas_value(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::Array(PhpArray::list(
            split_commas(s.as_bytes()).into_iter().map(Value::String),
        )),
        other => other.clone(),
    }
}

/// `isset($array[$key])`: the key is there and its value is not `null`.
pub fn isset(array: &PhpArray, key: &str) -> bool {
    array
        .get(&php2rs_compatibility_tools::value::Key::from(key))
        .is_some_and(|v| !v.is_null())
}

/// `isset($v[$key])` of a value that may not be an array.
pub fn isset_in(v: &Value, key: &str) -> bool {
    v.as_array().is_some_and(|a| isset(a, key))
}
