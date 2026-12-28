//! The PHP functions the dumpers call, as PHP gives them: `(string)` of a
//! metadata value, `addslashes()`, `htmlspecialchars()` with
//! `ENT_XML1 | ENT_QUOTES`, `hash('sha1')`, `json_encode()` with
//! `JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE`,
//! `array_replace_recursive()` and the loose `in_array()`.
//!
//! Upstream: none

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::json::{
    JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE, encode,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use sha1::{Digest, Sha1};

/// `(string) $value` of a scalar, `null` or a `\Stringable` object; an
/// array or another object (PHP's "Array to string conversion" or
/// `\Error`) gives `"Array"` or an empty string.
pub(crate) fn string(value: &Value) -> String {
    match value {
        Value::Array(_) => "Array".to_owned(),
        other => other
            .to_php_string_or_stringable()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
    }
}

/// `addslashes($string)`: a backslash before `'`, `"` and `\`, and NUL
/// as `\0`.
pub(crate) fn addslashes(string: &str) -> String {
    let mut out = String::with_capacity(string.len());
    for c in string.chars() {
        match c {
            '\'' | '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out
}

/// `htmlspecialchars($string, ENT_XML1 | ENT_QUOTES, 'UTF-8')`. Rust
/// strings are valid UTF-8, so the empty string PHP gives for invalid
/// UTF-8 never happens here.
pub(crate) fn htmlspecialchars_xml1(string: &str) -> String {
    let mut out = String::with_capacity(string.len());
    for c in string.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// `json_encode($value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE)`;
/// `false` (an empty string once cast) when PHP cannot encode it.
pub(crate) fn json_encode(value: &Value) -> String {
    encode(value, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .unwrap_or_default()
}

/// `hash('sha1', $string)`: lowercase hexadecimal.
pub(crate) fn sha1(string: &str) -> String {
    let mut hex = String::with_capacity(40);
    for byte in Sha1::digest(string.as_bytes()) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// `array_replace_recursive($array, $replacements)`.
pub(crate) fn array_replace_recursive(array: &PhpArray, replacements: &PhpArray) -> PhpArray {
    let mut out = array.clone();
    for (key, value) in replacements.iter() {
        let merged = match (out.get(key), value) {
            (Some(Value::Array(base)), Value::Array(replacement)) => {
                Value::Array(array_replace_recursive(base, replacement))
            }
            _ => value.clone(),
        };
        out.insert(key.clone(), merged);
    }
    out
}

/// `in_array($needle, $haystack)` (loose comparison).
pub(crate) fn in_array_loose(needle: &Value, haystack: &[Value]) -> bool {
    haystack.iter().any(|value| loose_equals(needle, value))
}
