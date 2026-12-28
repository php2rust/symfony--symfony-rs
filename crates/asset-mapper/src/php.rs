//! The PHP built-ins the component calls that the workspace's crates do
//! not offer as such: `preg_replace_callback()` with
//! `PREG_OFFSET_CAPTURE` and a callback that may throw, and the
//! importmap renderer's escaping (`htmlspecialchars()` with flags,
//! `addslashes()`, `addcslashes()`, `strtr()`), `var_export()` of
//! data (the downloader's `installed.php`), and `version_compare()` (the update
//! checker and the auditor), which `php2rs_compatibility_tools::value::version` gives. Written
//! from PHP's documentation; no PHP source is used.
//!
//! Upstream: none

use php2rs_compatibility_tools::regex::{Groups, Pcre};

use crate::exception::{Class, Error, Result};

/// `preg_replace_callback($pattern, $callback, $subject, -1, $count,
/// PREG_OFFSET_CAPTURE)`: `callback` gets the subject and the byte
/// ranges of the groups (`None` for a group that did not take part).
/// A matching error is `preg_replace_callback()`'s null, as
/// [`MatchFailed`] with `preg_last_error_msg()`.
pub fn preg_replace_callback(
    pattern: &Pcre,
    subject: &[u8],
    mut callback: impl FnMut(&[u8], &Groups) -> Result<Vec<u8>>,
) -> std::result::Result<Result<Vec<u8>>, MatchFailed> {
    let mut out = Vec::with_capacity(subject.len());
    let mut last = 0;
    let mut pos = 0;
    while pos <= subject.len() {
        let groups = match pattern.captures_from(subject, pos) {
            Ok(Some(groups)) => groups,
            Ok(None) => break,
            Err(e) => return Err(MatchFailed(e.0)),
        };
        let Some((start, end)) = groups[0] else {
            break;
        };
        out.extend_from_slice(&subject[last..start]);
        match callback(subject, &groups) {
            Ok(replacement) => out.extend(replacement),
            Err(e) => return Ok(Err(e)),
        }
        last = end;
        pos = if end == start { end + 1 } else { end };
    }
    out.extend_from_slice(&subject[last.min(subject.len())..]);
    Ok(Ok(out))
}

/// `preg_last_error_msg()` after a failed `preg_*` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchFailed(pub String);

/// The text of group `n`, or `None`.
pub fn group<'a>(subject: &'a [u8], groups: &Groups, n: usize) -> Option<&'a [u8]> {
    groups
        .get(n)
        .copied()
        .flatten()
        .map(|(start, end)| &subject[start..end])
}

/// A pattern compiled once; a pattern the translation refuses is a bug
/// in this port, reported as a `\LogicException` where it is used.
pub fn compile(pattern: &[u8]) -> Result<Pcre> {
    Pcre::new(pattern).map_err(|e| Error::new(Class::PhpLogic, e.to_string()))
}

/// Which quotes `htmlspecialchars()` writes as entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quotes {
    /// `ENT_COMPAT`: `"` only.
    Double,
    /// `ENT_NOQUOTES`: neither.
    None,
}

/// `htmlspecialchars($string, $quotes [| ENT_SUBSTITUTE], 'UTF-8')`:
/// `& < >` (and `"` for [`Quotes::Double`]) as entities, existing
/// entities encoded again. Text that is not UTF-8 is `''`, or with
/// `substitute` (`ENT_SUBSTITUTE`) has each invalid sequence replaced
/// by U+FFFD.
pub fn htmlspecialchars(text: &[u8], quotes: Quotes, substitute: bool) -> Vec<u8> {
    let valid;
    let text = match std::str::from_utf8(text) {
        Ok(_) => text,
        Err(_) if substitute => {
            valid = String::from_utf8_lossy(text).into_owned().into_bytes();
            &valid
        }
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        match b {
            b'&' => out.extend_from_slice(b"&amp;"),
            b'<' => out.extend_from_slice(b"&lt;"),
            b'>' => out.extend_from_slice(b"&gt;"),
            b'"' if quotes == Quotes::Double => out.extend_from_slice(b"&quot;"),
            b => out.push(b),
        }
    }
    out
}
/// `addslashes($string)`: a backslash before `'`, `"`, `\` and NUL
/// (written `\0`).
/// (written `\\0`).
pub fn addslashes(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        match b {
            b'\'' | b'"' | b'\\' => {
                out.push(b'\\');
                out.push(b);
            }
            0 => out.extend_from_slice(b"\\0"),
            b => out.push(b),
        }
    }
    out
}

/// `addcslashes($string, $characters)` for printable characters (no
/// `..` range): a backslash before each.
pub fn addcslashes(text: &[u8], characters: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        if characters.contains(&b) {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

/// `preg_match_all($pattern, $subject)` (`PREG_PATTERN_ORDER`): the
/// groups of every match; after an empty match the search goes on one
/// character later.
pub fn preg_match_all(pattern: &Pcre, subject: &[u8]) -> Result<Vec<Groups>> {
    let mut all = Vec::new();
    let mut offset = 0;
    while offset <= subject.len() {
        let Some(groups) = pattern
            .captures_from(subject, offset)
            .map_err(|e| Error::new(Class::PhpRuntime, e.to_string()))?
        else {
            break;
        };
        let Some(Some((start, end))) = groups.first().copied() else {
            break;
        };
        offset = if end > start {
            end
        } else {
            // the next character (a UTF-8 sequence counts as one)
            end + subject[end..]
                .iter()
                .skip(1)
                .position(|b| b & 0xc0 != 0x80)
                .map_or(1, |n| n + 1)
        };
        all.push(groups);
    }
    Ok(all)
}

/// `strtr($string, $pairs)` with one-byte keys.
pub fn strtr_bytes(text: &[u8], pairs: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for &b in text {
        match pairs.iter().find(|(from, _)| *from == b) {
            Some((_, to)) => out.extend_from_slice(to),
            None => out.push(b),
        }
    }
    out
}

/// `var_export($value, true)` of data: arrays, strings, integers,
/// floats, booleans and null (objects and resources are not data and
/// are written as `NULL`, which `installed.php` never holds).
pub fn var_export(value: &php2rs_compatibility_tools::value::Value) -> Vec<u8> {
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

fn var_export_at(
    value: &php2rs_compatibility_tools::value::Value,
    level: usize,
    out: &mut Vec<u8>,
) {
    use php2rs_compatibility_tools::value::{Key, Value};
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

/// `get_debug_type($value)` for data (decoded JSON, a data file's
/// return value), which holds no objects or resources.
pub fn debug_type(value: &php2rs_compatibility_tools::value::Value) -> &'static str {
    use php2rs_compatibility_tools::value::Value;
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

pub use php2rs_compatibility_tools::value::version::version_compare;

#[cfg(test)]
mod tests {
    use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

    use super::var_export;

    fn string(text: &[u8]) -> Value {
        Value::from(PhpString::from(text.to_vec()))
    }

    fn array(pairs: Vec<(Key, Value)>) -> Value {
        let mut array = PhpArray::new();
        for (key, value) in pairs {
            array.insert(key, value);
        }
        Value::Array(array)
    }

    /// The recorded `var_export()` of the values `installed.php` may hold
    /// (tests/data/downloader.json, `scripts/record.sh
    /// asset-mapper-downloader`).
    #[test]
    fn var_export_as_php() {
        let json: serde_json::Value =
            serde_json::from_str(include_str!("../tests/data/downloader.json"))
                .unwrap_or_else(|e| panic!("downloader.json: {e}"));
        let encoded = json["var_export"]["base64"].as_str().unwrap_or_default();
        let expected = php2rs_compatibility_tools::value::base64::decode(encoded.as_bytes());

        let list = PhpArray::list([
            string(b"a"),
            Value::Int(1),
            Value::Int(-5),
            Value::Int(i64::MIN),
            Value::Float(1.5),
            Value::Float(0.1),
            Value::Float(1e100),
            Value::Float(-0.0),
            Value::Bool(true),
            Value::Bool(false),
            Value::Null,
            Value::Array(PhpArray::new()),
        ]);
        let value = array(vec![
            (Key::from_bytes(b"it's \\ a \0 string"), Value::Array(list)),
            (
                Key::Int(7),
                array(vec![(
                    Key::from_bytes(b"nested"),
                    array(vec![(
                        Key::from_bytes(b"deeper"),
                        array(vec![(Key::from_bytes(b"x"), string(b"y"))]),
                    )]),
                )]),
            ),
            (Key::from_bytes(b""), string(b"quote ' and \\")),
        ]);

        assert_eq!(
            String::from_utf8_lossy(&var_export(&value)),
            String::from_utf8_lossy(&expected)
        );
    }
}
