//! The PHP built-ins the component calls that the workspace's crates do
//! not offer as such: `preg_replace_callback()` with
//! `PREG_OFFSET_CAPTURE` and a callback that may throw, and the
//! importmap renderer's escaping (`htmlspecialchars()` with flags,
//! `addslashes()`, `addcslashes()`, `strtr()`), `var_export()` of
//! data (the downloader's `installed.php`) and `version_compare()` (the
//! update checker and the auditor). Written from PHP's documentation; no
//! PHP source is used.
//!
//! `version_compare()` follows PHP's documented algorithm (canonical
//! form, special forms `dev < alpha = a < beta = b < RC = rc < # < pl =
//! p`), as symfony--monolog-bundle-rs's port of it does;
//! `tests/data/versions.json` holds its results recorded from PHP 8.4.27.
//!
//! Upstream: none

use php_pcre::{Groups, Pcre};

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
pub fn var_export(value: &php_value::Value) -> Vec<u8> {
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

fn var_export_at(value: &php_value::Value, level: usize, out: &mut Vec<u8>) {
    use php_value::{Key, Value};
    match value {
        Value::Null | Value::Object(_) | Value::Resource(_) => out.extend_from_slice(b"NULL"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Int(i64::MIN) => out.extend_from_slice(b"-9223372036854775807-1"),
        Value::Int(n) => out.extend_from_slice(n.to_string().as_bytes()),
        Value::Float(f) => {
            out.extend_from_slice(php_value::numeric::var_export_float(*f).as_bytes());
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
pub fn debug_type(value: &php_value::Value) -> &'static str {
    use php_value::Value;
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

/// `version_compare($version1, $version2)`: -1, 0 or 1.
pub fn version_compare(version1: &[u8], version2: &[u8]) -> i32 {
    match (version1.is_empty(), version2.is_empty()) {
        (true, true) => return 0,
        (true, false) => return -1,
        (false, true) => return 1,
        (false, false) => {}
    }
    let v1 = canonical(version1);
    let v2 = canonical(version2);
    compare_canonical(&v1, &v2)
}

/// `version_compare($version1, $version2, $operator)` for `<`, `lt`,
/// `<=`, `le`, `>`, `gt`, `>=`, `ge`, `==`, `=`, `eq`, `!=`, `<>` and
/// `ne`; `None` for another operator (PHP's `ValueError`).
pub fn version_compare_op(version1: &[u8], version2: &[u8], operator: &str) -> Option<bool> {
    let c = version_compare(version1, version2);
    Some(match operator {
        "<" | "lt" => c == -1,
        "<=" | "le" => c != 1,
        ">" | "gt" => c == 1,
        ">=" | "ge" => c != -1,
        "==" | "=" | "eq" => c == 0,
        "!=" | "<>" | "ne" => c != 0,
        _ => return None,
    })
}

/// The canonical form: `-`, `_` and `+` become `.`, a `.` goes between
/// a digit and a non-digit, other non-alphanumeric characters become `.`,
/// and no two dots follow each other. A version that starts with `#` is
/// kept as it is.
fn canonical(version: &[u8]) -> Vec<u8> {
    if version.first() == Some(&b'#') {
        return version.to_vec();
    }
    let digit = |c: u8| c.is_ascii_digit() && c != b'.';
    let non_digit = |c: u8| !c.is_ascii_digit() && c != b'.';
    let mut out = Vec::with_capacity(version.len() * 2);
    let Some((&first, rest)) = version.split_first() else {
        return out;
    };
    out.push(first);
    let mut lp = first;
    for &c in rest {
        let last_is_dot = out.last() == Some(&b'.');
        if matches!(c, b'-' | b'_' | b'+') {
            if !last_is_dot {
                out.push(b'.');
            }
        } else if (non_digit(lp) && digit(c)) || (digit(lp) && non_digit(c)) {
            if !last_is_dot {
                out.push(b'.');
            }
            out.push(c);
        } else if !c.is_ascii_alphanumeric() {
            if !last_is_dot {
                out.push(b'.');
            }
        } else {
            out.push(c);
        }
        lp = c;
    }
    // PHP 8.4 drops a trailing dot (PHP 8.3 kept it: "1." < "1").
    if out.last() == Some(&b'.') {
        out.pop();
    }
    out
}

/// The order of a special form, by the longest name that starts it
/// (in PHP's list order); -6 for none.
fn special_form_order(form: &[u8]) -> i32 {
    const FORMS: [(&[u8], i32); 10] = [
        (b"dev", 0),
        (b"alpha", 1),
        (b"a", 1),
        (b"beta", 2),
        (b"b", 2),
        (b"RC", 3),
        (b"rc", 3),
        (b"#", 4),
        (b"pl", 5),
        (b"p", 5),
    ];
    FORMS
        .iter()
        .find(|(name, _)| form.starts_with(name))
        .map_or(-6, |(_, order)| *order)
}

fn compare_special(a: &[u8], b: &[u8]) -> i32 {
    match special_form_order(a).cmp(&special_form_order(b)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// `strtol($s, NULL, 10)` of a part that starts with a digit.
fn strtol(part: &[u8]) -> i64 {
    part.iter()
        .take_while(|c| c.is_ascii_digit())
        .fold(0_i64, |n, &c| {
            n.saturating_mul(10).saturating_add(i64::from(c - b'0'))
        })
}

const NUMBER: &[u8] = b"#N#";

/// PHP's walk over the two canonical versions: part by part while both
/// have text left and each part so far was followed by a dot; then, if
/// the parts were equal, what follows the last part decides.
fn compare_canonical(v1: &[u8], v2: &[u8]) -> i32 {
    let (mut p1, mut p2) = (v1, v2);
    let (mut n1, mut n2) = (true, true);
    let mut compare = 0;
    while !p1.is_empty() && !p2.is_empty() && n1 && n2 {
        let (part1, rest1) = split_part(p1);
        let (part2, rest2) = split_part(p2);
        n1 = rest1.is_some();
        n2 = rest2.is_some();
        let d1 = part1.first().is_some_and(u8::is_ascii_digit);
        let d2 = part2.first().is_some_and(u8::is_ascii_digit);
        compare = match (d1, d2) {
            (true, true) => match strtol(part1).cmp(&strtol(part2)) {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            },
            (false, false) => compare_special(part1, part2),
            (true, false) => compare_special(NUMBER, part2),
            (false, true) => compare_special(part1, NUMBER),
        };
        if compare != 0 {
            return compare;
        }
        if let Some(rest) = rest1 {
            p1 = rest;
        }
        if let Some(rest) = rest2 {
            p2 = rest;
        }
    }
    if n1 {
        if p1.first().is_some_and(u8::is_ascii_digit) {
            1
        } else {
            version_compare(p1, NUMBER)
        }
    } else if n2 {
        if p2.first().is_some_and(u8::is_ascii_digit) {
            -1
        } else {
            version_compare(NUMBER, p2)
        }
    } else {
        compare
    }
}

/// The text up to the first dot, and what follows the dot if there is
/// one.
fn split_part(s: &[u8]) -> (&[u8], Option<&[u8]>) {
    s.iter()
        .position(|&c| c == b'.')
        .map_or((s, None), |i| (&s[..i], Some(&s[i + 1..])))
}

#[cfg(test)]
mod tests {
    use php_value::{Key, PhpArray, PhpString, Value};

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
        let expected = php_value::base64::decode(encoded.as_bytes());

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

    /// `version_compare()` with and without an operator, on every pair of
    /// the recorded versions (tests/data/versions.json).
    #[test]
    fn version_compare_matches_php() {
        let data = include_str!("../tests/data/versions.json");
        let rows: serde_json::Value = serde_json::from_str(data).unwrap_or_default();
        let rows = rows.as_array().cloned().unwrap_or_default();
        assert_eq!(1600, rows.len());
        let mut wrong = Vec::new();
        for row in rows {
            let a = row["a"].as_str().unwrap_or_default();
            let b = row["b"].as_str().unwrap_or_default();
            let expected = row["compare"].as_i64().unwrap_or(2);
            if i64::from(super::version_compare(a.as_bytes(), b.as_bytes())) != expected {
                wrong.push(format!("{a:?} {b:?}: {expected}"));
            }
            for (operator, expected) in row["operators"].as_object().cloned().unwrap_or_default() {
                let got = super::version_compare_op(a.as_bytes(), b.as_bytes(), &operator);
                if got != expected.as_bool() {
                    wrong.push(format!("{a:?} {operator} {b:?}: {expected}"));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
