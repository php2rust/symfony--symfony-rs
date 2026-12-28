//! The PHP functions the loaders and the translator's cache call, for the
//! values they meet: `var_export()` of catalogue data, `stripcslashes()`,
//! `parse_ini_file()`, `json_decode()` and the CSV functions.
//!
//! Upstream: none

pub mod csv;
pub mod ini;
pub mod xml_writer;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `var_export($value, true)` of data: arrays, strings, integers, floats,
/// booleans and null (an object is not data here and is written as
/// `NULL`).
pub fn var_export(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    var_export_at(value, 1, &mut out);
    out
}

fn spaces(out: &mut Vec<u8>, count: usize) {
    out.resize(out.len() + count, b' ');
}

/// A single-quoted string: `\\` and `\'` escaped, a NUL byte written as
/// `' . "\0" . '`.
fn export_string(text: &[u8], out: &mut Vec<u8>) {
    out.push(b'\'');
    for &c in text {
        match c {
            b'\'' | b'\\' => out.extend_from_slice(&[b'\\', c]),
            0 => out.extend_from_slice(b"' . \"\\0\" . '"),
            _ => out.push(c),
        }
    }
    out.push(b'\'');
}

fn var_export_at(value: &Value, level: usize, out: &mut Vec<u8>) {
    match value {
        Value::Null | Value::Object(_) | Value::Resource(_) => out.extend_from_slice(b"NULL"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Int(i64::MIN) => out.extend_from_slice(b"-9223372036854775807-1"),
        Value::Int(n) => out.extend_from_slice(n.to_string().as_bytes()),
        Value::Float(f) => {
            out.extend_from_slice(
                php2rs_compatibility_tools::value::numeric::var_export_float(*f).as_bytes(),
            );
        }
        Value::String(text) => export_string(text.as_bytes(), out),
        Value::Array(array) => {
            if level > 1 {
                out.push(b'\n');
                spaces(out, level - 1);
            }
            out.extend_from_slice(b"array (\n");
            for (key, item) in array.iter() {
                spaces(out, level + 1);
                match key {
                    Key::Int(n) => out.extend_from_slice(n.to_string().as_bytes()),
                    Key::Str(name) => export_string(name.as_bytes(), out),
                }
                out.extend_from_slice(b" => ");
                var_export_at(item, level + 2, out);
                out.extend_from_slice(b",\n");
            }
            if level > 1 {
                spaces(out, level - 1);
            }
            out.push(b')');
        }
    }
}

const fn hex_digit(c: u8) -> u32 {
    match c {
        b'0'..=b'9' => (c - b'0') as u32,
        b'a'..=b'f' => (c - b'a' + 10) as u32,
        _ => (c - b'A' + 10) as u32,
    }
}

/// The low byte of an escape's value, as PHP keeps it (`(char) value`).
fn low_byte(value: u32) -> u8 {
    value.to_le_bytes()[0]
}

/// `stripcslashes()`: C escapes (`\n`, `\t`, `\r`, `\a`, `\v`, `\b`,
/// `\f`, `\xHH`, octal `\OOO`) decoded; another escaped byte is itself.
pub fn stripcslashes(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] != b'\\' {
            out.push(s[i]);
            i += 1;
            continue;
        }
        i += 1;
        let Some(&c) = s.get(i) else { break };
        match c {
            b'n' => out.push(b'\n'),
            b't' => out.push(b'\t'),
            b'r' => out.push(b'\r'),
            b'a' => out.push(0x07),
            b'v' => out.push(0x0b),
            b'b' => out.push(0x08),
            b'f' => out.push(0x0c),
            b'x' if s.get(i + 1).is_some_and(u8::is_ascii_hexdigit) => {
                let mut value = 0u32;
                let mut j = i + 1;
                while j < s.len() && j < i + 3 && s[j].is_ascii_hexdigit() {
                    value = value * 16 + hex_digit(s[j]);
                    j += 1;
                }
                out.push(low_byte(value));
                i = j;
                continue;
            }
            b'0'..=b'7' => {
                let mut value = 0u32;
                let mut j = i;
                while j < s.len() && j < i + 3 && matches!(s[j], b'0'..=b'7') {
                    value = value * 8 + u32::from(s[j] - b'0');
                    j += 1;
                }
                out.push(low_byte(value));
                i = j;
                continue;
            }
            other => out.push(other),
        }
        i += 1;
    }
    out
}

/// Why `json_decode()` failed: `json_last_error()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonError {
    /// `JSON_ERROR_DEPTH`.
    Depth,
    /// `JSON_ERROR_CTRL_CHAR`.
    CtrlChar,
    /// `JSON_ERROR_SYNTAX`.
    Syntax,
    /// `JSON_ERROR_UTF8`.
    Utf8,
}

/// `json_decode($data, true)`: objects as arrays (a key that is a decimal
/// integer becomes an integer key, as PHP's arrays do).
pub fn json_decode(text: &[u8]) -> Result<Value, JsonError> {
    fn convert(json: serde_json::Value) -> Value {
        match json {
            serde_json::Value::Null => Value::Null,
            serde_json::Value::Bool(b) => Value::Bool(b),
            serde_json::Value::Number(n) => match n.as_i64() {
                Some(i) => Value::Int(i),
                None => Value::Float(n.as_f64().unwrap_or(0.0)),
            },
            serde_json::Value::String(s) => Value::string(s),
            serde_json::Value::Array(items) => {
                Value::Array(PhpArray::list(items.into_iter().map(convert)))
            }
            serde_json::Value::Object(map) => {
                let mut array = PhpArray::new();
                for (key, value) in map {
                    array.insert(Key::from(key.as_str()), convert(value));
                }
                Value::Array(array)
            }
        }
    }
    if std::str::from_utf8(text).is_err() {
        return Err(JsonError::Utf8);
    }
    serde_json::from_slice::<serde_json::Value>(text)
        .map(convert)
        .map_err(|e| {
            if e.to_string().starts_with("recursion limit") {
                JsonError::Depth
            } else if e.to_string().starts_with("control character") {
                JsonError::CtrlChar
            } else {
                JsonError::Syntax
            }
        })
}

/// `addcslashes($str, "\0..\37\42\134")`: the control characters, `"` and
/// `\` escaped (`\n`, `\t`, `\r`, `\a`, `\v`, `\b` and `\f` by letter, the
/// other control characters in octal).
pub fn addcslashes_po(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for &c in s {
        if c < 32 {
            out.push(b'\\');
            match c {
                b'\n' => out.push(b'n'),
                b'\t' => out.push(b't'),
                b'\r' => out.push(b'r'),
                0x07 => out.push(b'a'),
                0x0b => out.push(b'v'),
                0x08 => out.push(b'b'),
                0x0c => out.push(b'f'),
                _ => out.extend_from_slice(format!("{c:03o}").as_bytes()),
            }
        } else if c == b'"' || c == b'\\' {
            out.push(b'\\');
            out.push(c);
        } else {
            out.push(c);
        }
    }
    out
}
