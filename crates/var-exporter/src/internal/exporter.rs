//! Port of Symfony\Component\VarExporter\Internal\Exporter.php: `export()`
//! of scalars, enum cases and arrays (its `exportSingleLine()` and
//! `exportWrapped()` included). Other objects and resources are refused
//! with upstream's `UnexpectedValueException` message:
//! `VarExporter::export()` gives it only the payload of
//! `deepclone_to_array()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-exporter Internal/Exporter.php

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::var_exporter::Error;

/// The case name of an enum case.
fn enum_name(object: &Object) -> &str {
    object.downcast_ref::<EnumCase>().map_or("", EnumCase::name)
}

/// `class Exporter`: static methods only.
#[derive(Debug, Clone, Copy)]
pub struct Exporter;

/// The characters `export()` writes as double-quoted escapes, with their
/// escape: `"\0"`, `"\r"`, `"\n"` and the bidirectional controls.
const SPECIAL: &[(&[u8], &str)] = &[
    (b"\0", "\\0"),
    (b"\r", "\\r"),
    (b"\n", "\\n"),
    ("\u{202A}".as_bytes(), "\\u{202A}"),
    ("\u{202B}".as_bytes(), "\\u{202B}"),
    ("\u{202D}".as_bytes(), "\\u{202D}"),
    ("\u{202E}".as_bytes(), "\\u{202E}"),
    ("\u{2066}".as_bytes(), "\\u{2066}"),
    ("\u{2067}".as_bytes(), "\\u{2067}"),
    ("\u{2068}".as_bytes(), "\\u{2068}"),
    ("\u{202C}".as_bytes(), "\\u{202C}"),
    ("\u{2069}".as_bytes(), "\\u{2069}"),
];

fn special_at(code: &[u8], at: usize) -> Option<(usize, &'static str)> {
    SPECIAL
        .iter()
        .find(|(bytes, _)| code[at..].starts_with(bytes))
        .map(|(bytes, escape)| (bytes.len(), *escape))
}

impl Exporter {
    /// `Exporter::export($value, $indent)`: the code, as bytes (a string
    /// is written as its bytes, which need not be UTF-8).
    pub fn export(value: &Value, indent: &str) -> Result<Vec<u8>, Error> {
        match value {
            Value::Int(i) => Ok(i.to_string().into_bytes()),
            Value::Float(f) => {
                Ok(php2rs_compatibility_tools::value::numeric::var_export_float(*f).into_bytes())
            }
            Value::Array(a) if a.is_empty() => Ok(b"[]".to_vec()),
            Value::Bool(false) => Ok(b"false".to_vec()),
            Value::Bool(true) => Ok(b"true".to_vec()),
            Value::Null => Ok(b"null".to_vec()),
            Value::String(s) => Ok(Self::export_string(s.as_bytes(), indent)),
            Value::Array(a) => Self::export_array(a, indent),
            // '\\'.ltrim(var_export($value, true), '\\')
            Value::Object(o) if o.downcast_ref::<EnumCase>().is_some() => {
                Ok(
                    format!("\\{}::{}", o.class().trim_start_matches('\\'), enum_name(o))
                        .into_bytes(),
                )
            }
            Value::Object(_) | Value::Resource(_) => Err(Error(format!(
                "Cannot export value of type \"{}\".",
                value.debug_type()
            ))),
        }
    }

    /// `export()` of an array key.
    fn export_key(key: &Key, indent: &str) -> Vec<u8> {
        match key {
            Key::Int(i) => i.to_string().into_bytes(),
            Key::Str(s) => Self::export_string(s.as_bytes(), indent),
        }
    }

    /// `export()` of a string: single-quoted, with runs of `\0`, `\r`,
    /// `\n` and bidirectional controls written as double-quoted escapes,
    /// a new line after each `\n` that ends a run or comes before another
    /// escape.
    fn export_string(value: &[u8], indent: &str) -> Vec<u8> {
        if value.is_empty() {
            return b"''".to_vec();
        }
        let sub_indent = format!("{indent}    ");
        // sprintf("'%s'", addcslashes($value, "'\\"))
        let mut code = vec![b'\''];
        for &c in value {
            if c == b'\'' || c == b'\\' {
                code.push(b'\\');
            }
            code.push(c);
        }
        code.push(b'\'');

        let mut out = Vec::with_capacity(code.len());
        let mut count = 0;
        let mut at = 0;
        while at < code.len() {
            let Some(_) = special_at(&code, at) else {
                out.push(code[at]);
                at += 1;
                continue;
            };
            // the run, possessive
            let mut escaped = String::new();
            while let Some((len, escape)) = special_at(&code, at) {
                escaped.push_str(escape);
                at += len;
            }
            // `(.)`: one byte, never a new line (the run took them all);
            // the closing quote always follows
            let next = code[at];
            at += 1;
            count += 1;
            // str_replace('\n\\', '\n"'."\n".$subIndent.'."\\', ...)
            let escaped = escaped.replace("\\n\\", &format!("\\n\"\n{sub_indent}.\"\\"));
            let m1 = format!("'.\"{escaped}\".'");
            if next == b'\'' {
                out.extend_from_slice(&m1.as_bytes()[..m1.len() - 2]);
            } else if m1.ends_with("n\".'") {
                out.extend_from_slice(&m1.as_bytes()[..m1.len() - 2]);
                out.push(b'\n');
                out.extend_from_slice(sub_indent.as_bytes());
                out.extend_from_slice(b".'");
                out.push(next);
            } else {
                out.extend_from_slice(m1.as_bytes());
                out.push(next);
            }
        }
        if count > 0 && out.starts_with(b"''.") {
            out.drain(..3);
        }
        out
    }

    fn export_array(value: &PhpArray, indent: &str) -> Result<Vec<u8>, Error> {
        let sub_indent = format!("{indent}    ");
        let mut j: Option<i64> = None;
        let mut code: Vec<u8> = Vec::new();
        let mut is_flat = !indent.is_empty();
        let mut size = 0usize;
        for (k, v) in value.iter() {
            code.extend_from_slice(sub_indent.as_bytes());
            if !is_next_index(k, j) {
                code.extend_from_slice(&Self::export_key(k, &sub_indent));
                code.extend_from_slice(b" => ");
                size += 1;
            }
            if let Key::Int(i) = k
                && j.is_none_or(|j| *i > j)
            {
                j = Some(*i);
            }
            if matches!(v, Value::Array(_)) {
                is_flat = false;
            }
            code.extend_from_slice(&Self::export(v, &sub_indent)?);
            code.extend_from_slice(b",\n");
            size += 1;
        }
        if !is_flat {
            return Ok(bracketed(&code, indent));
        }
        // single line: the content fits within the 20-items budget
        if size <= 20 {
            return Self::export_single_line(value, indent);
        }
        Self::export_wrapped(value, indent)
    }

    fn export_single_line(value: &PhpArray, indent: &str) -> Result<Vec<u8>, Error> {
        let mut j: Option<i64> = None;
        let mut code: Vec<u8> = b"[".to_vec();
        for (k, v) in value.iter() {
            if code != b"[" {
                code.extend_from_slice(b", ");
            }
            if !is_next_index(k, j) {
                code.extend_from_slice(&Self::export_key(k, indent));
                code.extend_from_slice(b" => ");
            }
            if let Key::Int(i) = k
                && j.is_none_or(|j| *i > j)
            {
                j = Some(*i);
            }
            code.extend_from_slice(&Self::export(v, indent)?);
        }
        code.push(b']');
        Ok(code)
    }

    fn export_wrapped(value: &PhpArray, indent: &str) -> Result<Vec<u8>, Error> {
        // pack values onto each line; before appending the next value,
        // check that the line would still hold <= 20 items
        let sub_indent = format!("{indent}    ");
        let mut j: Option<i64> = None;
        let mut code: Vec<u8> = Vec::new();
        let mut line: Vec<u8> = Vec::new();
        let mut line_size = 0usize;
        for (k, v) in value.iter() {
            let mut part: Vec<u8> = Vec::new();
            let mut part_size = 1usize;
            if !is_next_index(k, j) {
                part.extend_from_slice(&Self::export_key(k, &sub_indent));
                part.extend_from_slice(b" => ");
                part_size += 1;
            }
            if let Key::Int(i) = k
                && j.is_none_or(|j| *i > j)
            {
                j = Some(*i);
            }
            part.extend_from_slice(&Self::export(v, &sub_indent)?);
            part.push(b',');
            if !line.is_empty() && line_size + part_size > 20 {
                code.extend_from_slice(sub_indent.as_bytes());
                code.extend_from_slice(&line);
                code.push(b'\n');
                line = part;
                line_size = part_size;
            } else {
                if !line.is_empty() {
                    line.push(b' ');
                }
                line.extend_from_slice(&part);
                line_size += part_size;
            }
        }
        if !line.is_empty() {
            code.extend_from_slice(sub_indent.as_bytes());
            code.extend_from_slice(&line);
            code.push(b'\n');
        }
        Ok(bracketed(&code, indent))
    }
}

/// `"[\n$code$indent]"`.
fn bracketed(code: &[u8], indent: &str) -> Vec<u8> {
    let mut out = b"[\n".to_vec();
    out.extend_from_slice(code);
    out.extend_from_slice(indent.as_bytes());
    out.push(b']');
    out
}

/// `\is_int($k) && 0 <= $k && 1 === $k - ($j ?? -1)`: the key a list
/// would give next.
fn is_next_index(key: &Key, j: Option<i64>) -> bool {
    matches!(key, Key::Int(i) if *i >= 0 && i.checked_sub(j.unwrap_or(-1)) == Some(1))
}
