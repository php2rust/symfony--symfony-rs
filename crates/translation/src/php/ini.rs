//! `parse_ini_file($file, true)` (`INI_SCANNER_NORMAL`), for
//! `IniFileLoader`: sections, `key = value`, `key[]` and `key[name]`,
//! quoted values, comments, and the `true`/`on`/`yes` and
//! `false`/`off`/`no`/`none`/`null` words. A copy of
//! symfony-dependency-injection's `IniFileLoader` reader, without PHP
//! constants: a bare word is kept as it is.
//!
//! Upstream: none

use php_value::{Key, PhpArray, Value};

fn trim(s: &[u8]) -> &[u8] {
    let s = rtrim(s);
    let start = s
        .iter()
        .position(|b| !b" \t\n\r\0\x0B".contains(b))
        .unwrap_or(s.len());
    &s[start..]
}

fn rtrim(s: &[u8]) -> &[u8] {
    let end = s
        .iter()
        .rposition(|b| !b" \t\n\r\0\x0B".contains(b))
        .map_or(0, |i| i + 1);
    &s[..end]
}

/// `parse_ini_string($content, true, $raw ? INI_SCANNER_RAW :
/// INI_SCANNER_NORMAL)`; `None` is PHP's `false` (a syntax error).
pub fn parse_ini(content: &[u8], raw: bool) -> Option<PhpArray> {
    let mut result = PhpArray::new();
    let mut section: Option<Key> = None;

    for line in content.split(|&b| b == b'\n') {
        let line = trim(line);
        if line.is_empty() || line[0] == b';' {
            continue;
        }
        if line[0] == b'[' {
            let close = line.iter().position(|&b| b == b']')?;
            let rest = trim(&line[close + 1..]);
            if !rest.is_empty() && rest[0] != b';' {
                return None;
            }
            let name = trim(&line[1..close]);
            let key = Key::from_bytes(name);
            if !matches!(result.get(&key), Some(Value::Array(_))) {
                result.insert(key.clone(), Value::Array(PhpArray::new()));
            }
            section = Some(key);
            continue;
        }

        let eq = line.iter().position(|&b| b == b'=')?;
        let raw_key = trim(&line[..eq]);
        if raw_key.is_empty() || raw_key.iter().any(|b| b"{}|&~!()^\"".contains(b)) {
            return None;
        }
        let value = parse_value(trim_start(&line[eq + 1..]), raw)?;

        // `key[]` and `key[name]`
        let (name, offset) = match raw_key.iter().position(|&b| b == b'[') {
            Some(open) => {
                if raw_key.last() != Some(&b']') {
                    return None;
                }
                let offset = trim(&raw_key[open + 1..raw_key.len() - 1]);
                (trim(&raw_key[..open]), Some(offset))
            }
            None => (raw_key, None),
        };
        if name.is_empty() {
            return None;
        }

        let target = match &section {
            Some(key) => match result.get_mut(key) {
                Some(Value::Array(a)) => a,
                _ => return None,
            },
            None => &mut result,
        };
        let name = Key::from_bytes(name);
        match offset {
            None => target.insert(name, Value::String(value.into())),
            Some(offset) => {
                if !matches!(target.get(&name), Some(Value::Array(_))) {
                    target.insert(name.clone(), Value::Array(PhpArray::new()));
                }
                let Some(Value::Array(array)) = target.get_mut(&name) else {
                    return None;
                };
                if offset.is_empty() {
                    array.push(Value::String(value.into())).ok()?;
                } else {
                    array.insert(Key::from_bytes(offset), Value::String(value.into()));
                }
            }
        }
    }

    Some(result)
}

fn trim_start(s: &[u8]) -> &[u8] {
    let start = s
        .iter()
        .position(|b| !b" \t\r\0\x0B".contains(b))
        .unwrap_or(s.len());
    &s[start..]
}

/// A value after `=`, leading whitespace removed.
fn parse_value(value: &[u8], raw: bool) -> Option<Vec<u8>> {
    if raw {
        // the text up to a comment outside double quotes, kept as it is
        // (with the whitespace before the comment); a value that is
        // only a double-quoted string loses its quotes
        let mut in_quotes = false;
        let mut comment = None;
        for (i, &b) in value.iter().enumerate() {
            match b {
                b'"' => in_quotes = !in_quotes,
                b';' if !in_quotes => {
                    comment = Some(i);
                    break;
                }
                _ => {}
            }
        }
        if let Some(i) = comment {
            return Some(value[..i].to_vec());
        }
        let v = rtrim(value);
        return Some(if v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"' {
            v[1..v.len() - 1].to_vec()
        } else {
            v.to_vec()
        });
    }

    if let Some(&quote @ (b'"' | b'\'')) = value.first() {
        let close = value[1..].iter().position(|&b| b == quote)? + 1;
        let rest = trim(&value[close + 1..]);
        if !rest.is_empty() && rest[0] != b';' {
            return None;
        }
        return Some(value[1..close].to_vec());
    }
    {
        {
            let end = value.iter().position(|&b| b == b';').unwrap_or(value.len());
            let v = trim(&value[..end]);
            if v.iter().any(|b| b"{}|&~![()^\"'".contains(b)) {
                return None;
            }
            Some(match v.to_ascii_lowercase().as_slice() {
                b"true" | b"on" | b"yes" => b"1".to_vec(),
                b"false" | b"off" | b"no" | b"none" | b"null" => Vec::new(),
                _ => v.to_vec(),
            })
        }
    }
}
