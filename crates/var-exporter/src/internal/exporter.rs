//! Port of Symfony\Component\VarExporter\Internal\Exporter.php: `export()`
//! of scalars and arrays (its `exportSingleLine()` and `exportWrapped()`
//! included). The object-graph part (`prepare()`, hydrators) is not
//! ported: objects, enums and resources are refused.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-exporter Internal/Exporter.php

use php_value::{Key, PhpArray, Value};

use crate::var_exporter::Error;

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

fn bytes_to_string(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

impl Exporter {
    /// `Exporter::export($value, $indent)`.
    pub fn export(value: &Value, indent: &str) -> Result<String, Error> {
        match value {
            Value::Int(i) => Ok(i.to_string()),
            Value::Float(f) => Ok(php_value::numeric::var_export_float(*f)),
            Value::Array(a) if a.is_empty() => Ok("[]".into()),
            Value::Bool(false) => Ok("false".into()),
            Value::Bool(true) => Ok("true".into()),
            Value::Null => Ok("null".into()),
            Value::String(s) => Ok(Self::export_string(s.as_bytes(), indent)),
            Value::Array(a) => Self::export_array(a, indent),
            Value::Object(_) | Value::Resource(_) => Err(Error(format!(
                "Cannot export value of type \"{}\": objects, enums and resources are not ported.",
                value.debug_type()
            ))),
        }
    }

    /// `export()` of an array key.
    fn export_key(key: &Key, indent: &str) -> String {
        match key {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => Self::export_string(s.as_bytes(), indent),
        }
    }

    /// `export()` of a string: single-quoted, with runs of `\0`, `\r`,
    /// `\n` and bidirectional controls written as double-quoted escapes,
    /// a new line after each `\n` that ends a run or comes before another
    /// escape.
    fn export_string(value: &[u8], indent: &str) -> String {
        if value.is_empty() {
            return "''".into();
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
        bytes_to_string(out)
    }

    fn export_array(value: &PhpArray, indent: &str) -> Result<String, Error> {
        let sub_indent = format!("{indent}    ");
        let mut j: i64 = -1;
        let mut code = String::new();
        let mut is_flat = !indent.is_empty();
        let mut size = 0usize;
        for (k, v) in value.iter() {
            code.push_str(&sub_indent);
            if !is_next_index(k, j) {
                code.push_str(&Self::export_key(k, &sub_indent));
                code.push_str(" => ");
                size += 1;
            }
            if let Key::Int(i) = k
                && *i > j
            {
                j = *i;
            }
            if matches!(v, Value::Array(_)) {
                is_flat = false;
            }
            code.push_str(&Self::export(v, &sub_indent)?);
            code.push_str(",\n");
            size += 1;
        }
        if !is_flat {
            return Ok(format!("[\n{code}{indent}]"));
        }
        // single line: the content fits within the 20-items budget
        if size <= 20 {
            return Self::export_single_line(value, indent);
        }
        Self::export_wrapped(value, indent)
    }

    fn export_single_line(value: &PhpArray, indent: &str) -> Result<String, Error> {
        let mut j: i64 = -1;
        let mut code = String::from("[");
        for (k, v) in value.iter() {
            if code != "[" {
                code.push_str(", ");
            }
            if !is_next_index(k, j) {
                code.push_str(&Self::export_key(k, indent));
                code.push_str(" => ");
            }
            if let Key::Int(i) = k
                && *i > j
            {
                j = *i;
            }
            code.push_str(&Self::export(v, indent)?);
        }
        code.push(']');
        Ok(code)
    }

    fn export_wrapped(value: &PhpArray, indent: &str) -> Result<String, Error> {
        // pack values onto each line; before appending the next value,
        // check that the line would still hold <= 20 items
        let sub_indent = format!("{indent}    ");
        let mut j: i64 = -1;
        let mut code = String::new();
        let mut line = String::new();
        let mut line_size = 0usize;
        for (k, v) in value.iter() {
            let mut part = String::new();
            let mut part_size = 1usize;
            if !is_next_index(k, j) {
                part.push_str(&Self::export_key(k, &sub_indent));
                part.push_str(" => ");
                part_size += 1;
            }
            if let Key::Int(i) = k
                && *i > j
            {
                j = *i;
            }
            part.push_str(&Self::export(v, &sub_indent)?);
            part.push(',');
            if !line.is_empty() && line_size + part_size > 20 {
                code.push_str(&sub_indent);
                code.push_str(&line);
                code.push('\n');
                line = part;
                line_size = part_size;
            } else {
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(&part);
                line_size += part_size;
            }
        }
        if !line.is_empty() {
            code.push_str(&sub_indent);
            code.push_str(&line);
            code.push('\n');
        }
        Ok(format!("[\n{code}{indent}]"))
    }
}

/// `\is_int($k) && 1 === $k - $j`: the key a list would give next.
fn is_next_index(key: &Key, j: i64) -> bool {
    matches!(key, Key::Int(i) if i.checked_sub(j) == Some(1))
}
