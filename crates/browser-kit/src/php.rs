//! The PHP built-ins browser-kit calls that php-value lacks, written from
//! PHP's documented behaviour.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::error::Error;

/// `sprintf($format, $arg)` for the formats `wrapContent()` takes: `%s`,
/// `%N$s` and `%%`. Another conversion is refused (PHP would format a
/// number, or throw a `ValueError` for an unknown one).
///
/// # Errors
///
/// `\ValueError` for another conversion, `\ArgumentCountError` when the
/// format wants more arguments.
pub fn sprintf_s(format: &[u8], args: &[&[u8]]) -> Result<Vec<u8>, Error> {
    let mut out = Vec::with_capacity(format.len() + args.iter().map(|a| a.len()).sum::<usize>());
    let mut next = 0;
    let mut rest = format;
    while let Some(at) = rest.iter().position(|&c| c == b'%') {
        out.extend_from_slice(&rest[..at]);
        let spec = &rest[at + 1..];
        if let Some(after) = spec.strip_prefix(b"%") {
            out.push(b'%');
            rest = after;
            continue;
        }
        let digits = spec.iter().take_while(|c| c.is_ascii_digit()).count();
        let (index, conversion) = if digits > 0 && spec[digits..].starts_with(b"$") {
            let n: usize = std::str::from_utf8(&spec[..digits])
                .ok()
                .and_then(|d| d.parse().ok())
                .unwrap_or(0);
            (n.checked_sub(1), &spec[digits + 1..])
        } else {
            let index = next;
            next += 1;
            (Some(index), spec)
        };
        let Some(after) = conversion.strip_prefix(b"s") else {
            return Err(Error::Thrown(
                php2rs_compatibility_tools::value::Thrown::new(
                    "ValueError",
                    "Unsupported format",
                    0,
                ),
            ));
        };
        match index.and_then(|i| args.get(i)) {
            Some(arg) => out.extend_from_slice(arg),
            None => {
                return Err(Error::Thrown(
                    php2rs_compatibility_tools::value::Thrown::new(
                        "ArgumentCountError",
                        format!(
                            "{} arguments are required, {} given",
                            args.len() + 2,
                            args.len() + 1
                        ),
                        0,
                    ),
                ));
            }
        }
        rest = after;
    }
    out.extend_from_slice(rest);
    Ok(out)
}

/// The parts of `parse_url($url)`, or `None` where PHP returns `false`.
#[must_use]
pub fn parse_url(url: &str) -> Option<php2rs_compatibility_tools::value::url::Url> {
    php2rs_compatibility_tools::value::url::parse_url(url.as_bytes())
}

/// A part of `parse_url()` as a string.
pub(crate) fn part(part: Option<&Vec<u8>>) -> Option<String> {
    Some(String::from_utf8_lossy(part?).into_owned())
}

/// PHP's truthiness of a string: neither `''` nor `'0'`.
#[must_use]
pub fn truthy_str(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

/// `array_merge($a, $b)` for arrays with string keys (server parameters):
/// a key of `$b` replaces the same key of `$a`; integer keys are
/// renumbered after `$a`'s.
#[must_use]
pub fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            php2rs_compatibility_tools::value::Key::Int(_) => {
                let _ = merged.push(value.clone());
            }
            php2rs_compatibility_tools::value::Key::Str(_) => {
                merged.insert(key.clone(), value.clone());
            }
        }
    }
    merged
}

/// `get_debug_type($value)` for what `json_decode()` returns.
#[must_use]
pub fn get_debug_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Resource(_) => "resource",
    }
}

/// `(string) $value`, as a Rust string (lossy for bytes that are not
/// UTF-8).
pub(crate) fn to_text(value: &Value) -> String {
    php2rs_compatibility_tools::value::ops::to_string(value).map_or_else(
        |_| String::new(),
        |s| String::from_utf8_lossy(s.as_bytes()).into_owned(),
    )
}
