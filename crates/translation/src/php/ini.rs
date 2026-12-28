//! `parse_ini_file($file, true)` (`INI_SCANNER_NORMAL`), for
//! `IniFileLoader`: sections, `key = value`, `key[]` and `key[name]`,
//! quoted values, comments, `${name}` of environment variables, and the
//! `true`/`on`/`yes` and `false`/`off`/`no`/`none`/`null` words. Written
//! from PHP 8.4.27's answers; no PHP source code. PHP constants are not
//! known: a bare word is kept as it is.
//!
//! What was observed of a value:
//!
//! - It is a series of quoted strings and bare texts, joined. The
//!   whitespace after a double-quoted string and before a quote is
//!   dropped. A word such as `true` stands alone, or it is an error.
//! - In double quotes, `\\`, `\"` and `\$` are the second character, and
//!   another backslash is kept. A `\"` at the end of a line or of the
//!   file is a backslash and the closing quote. A string can have line
//!   breaks.
//! - Single quotes keep everything up to the next one.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

const fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\0' | b'\x0B')
}

const fn is_line_end(b: u8) -> bool {
    matches!(b, b'\n' | b'\r')
}

fn trim(s: &[u8]) -> &[u8] {
    let s = trim_end(s);
    let start = s.iter().position(|&b| !is_blank(b)).unwrap_or(s.len());
    &s[start..]
}

fn trim_end(s: &[u8]) -> &[u8] {
    let end = s.iter().rposition(|&b| !is_blank(b)).map_or(0, |i| i + 1);
    &s[..end]
}

/// `b` of `a[b]`, without the quotes around it.
fn unquoted(offset: &[u8]) -> &[u8] {
    match offset {
        [b'"', inner @ .., b'"'] | [b'\'', inner @ .., b'\''] => inner,
        _ => offset,
    }
}

/// `parse_ini_string($content, true)`; `None` is PHP's `false` (a syntax
/// error).
pub fn parse_ini(content: &[u8]) -> Option<PhpArray> {
    let mut result = PhpArray::new();
    let mut section: Option<Key> = None;
    let mut reader = Reader(content);

    while !reader.0.is_empty() {
        reader.skip_while(|b| is_blank(b) || is_line_end(b));
        match reader.0.first() {
            None => break,
            Some(b';') => {
                reader.take_while(|b| !is_line_end(b));
                continue;
            }
            Some(b'[') => {
                let line = reader.take_while(|b| !is_line_end(b));
                let close = line.iter().position(|&b| b == b']')?;
                let rest = trim(&line[close + 1..]);
                if !rest.is_empty() && rest[0] != b';' {
                    return None;
                }
                let key = Key::from_bytes(trim(&line[1..close]));
                if !matches!(result.get(&key), Some(Value::Array(_))) {
                    result.insert(key.clone(), Value::Array(PhpArray::new()));
                }
                section = Some(key);
                continue;
            }
            Some(_) => {}
        }

        let raw_key = trim(reader.take_while(|b| !is_line_end(b) && b != b'='));
        // `key[]` and `key[name]`
        let (name, offset) = match raw_key.iter().position(|&b| b == b'[') {
            Some(open) => {
                let offset = raw_key[open + 1..].strip_suffix(b"]")?;
                (trim(&raw_key[..open]), Some(unquoted(trim(offset))))
            }
            None => (raw_key, None),
        };
        if name.is_empty() || name.iter().any(|b| b"{}|&~!()^\"".contains(b)) {
            return None;
        }
        if reader.0.first() != Some(&b'=') {
            // a key without a value is left out
            continue;
        }
        reader.0 = &reader.0[1..];
        let value = Value::String(reader.value()?.into());

        let target = match &section {
            Some(key) => match result.get_mut(key) {
                Some(Value::Array(a)) => a,
                _ => return None,
            },
            None => &mut result,
        };
        let name = Key::from_bytes(name);
        let Some(offset) = offset else {
            target.insert(name, value);
            continue;
        };
        if !matches!(target.get(&name), Some(Value::Array(_))) {
            target.insert(name.clone(), Value::Array(PhpArray::new()));
        }
        let Some(Value::Array(array)) = target.get_mut(&name) else {
            return None;
        };
        if offset.is_empty() {
            array.push(value).ok()?;
        } else {
            array.insert(Key::from_bytes(offset), value);
        }
    }

    Some(result)
}

/// The text not read yet.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take_while(&mut self, keep: impl Fn(u8) -> bool) -> &'a [u8] {
        let end = self.0.iter().position(|&b| !keep(b));
        let (taken, rest) = self.0.split_at(end.unwrap_or(self.0.len()));
        self.0 = rest;
        taken
    }

    fn skip_while(&mut self, skip: impl Fn(u8) -> bool) {
        self.take_while(skip);
    }

    /// A value after `=`, up to the end of its line.
    fn value(&mut self) -> Option<Vec<u8>> {
        let mut value = Vec::new();
        let mut parts = 0;
        self.skip_while(is_blank);
        loop {
            match self.0 {
                [] | [b'\n' | b'\r' | b';', ..] => {
                    self.skip_while(|b| !is_line_end(b));
                    return Some(value);
                }
                [b'"', rest @ ..] => {
                    self.0 = rest;
                    self.double_quoted(&mut value)?;
                    self.skip_while(is_blank);
                }
                [b'\'', rest @ ..] => {
                    self.0 = rest;
                    value.extend_from_slice(self.take_while(|b| b != b'\''));
                    self.0 = self.0.strip_prefix(b"'")?;
                }
                [b'$', b'{', rest @ ..] => {
                    self.0 = rest;
                    self.variable(&mut value)?;
                }
                _ => {
                    let text = trim_end(self.bare_text());
                    if text.iter().any(|b| b"{}|&~![()^=".contains(b)) {
                        return None;
                    }
                    let end = text.iter().position(|&b| is_blank(b));
                    let word = text[..end.unwrap_or(text.len())].to_ascii_lowercase();
                    let constant: Option<&[u8]> = match word.as_slice() {
                        b"true" | b"on" | b"yes" => Some(b"1"),
                        b"false" | b"off" | b"no" | b"none" | b"null" => Some(b""),
                        _ => None,
                    };
                    let Some(constant) = constant else {
                        value.extend_from_slice(text);
                        parts += 1;
                        continue;
                    };
                    let alone = matches!(self.0, [] | [b'\n' | b'\r' | b';', ..]);
                    if parts > 0 || end.is_some() || !alone {
                        return None;
                    }
                    value.extend_from_slice(constant);
                }
            }
            parts += 1;
        }
    }

    /// The text up to a quote, a comment, a `${` or the end of the line.
    fn bare_text(&mut self) -> &'a [u8] {
        let mut end = 0;
        while let Some(&b) = self.0.get(end)
            && !is_line_end(b)
            && !matches!(b, b'"' | b'\'' | b';')
            && !(b == b'$' && self.0.get(end + 1) == Some(&b'{'))
        {
            end += 1;
        }
        let (text, rest) = self.0.split_at(end);
        self.0 = rest;
        text
    }

    /// The rest of a double-quoted string and its closing quote.
    fn double_quoted(&mut self, value: &mut Vec<u8>) -> Option<()> {
        loop {
            value.extend_from_slice(self.take_while(|b| !matches!(b, b'"' | b'\\' | b'$')));
            match self.0 {
                [] => return None,
                [b'"', rest @ ..] => {
                    self.0 = rest;
                    return Some(());
                }
                [b'\\', b'"', rest @ ..] if rest.first().is_none_or(|&b| is_line_end(b)) => {
                    value.push(b'\\');
                    self.0 = rest;
                    return Some(());
                }
                [b'\\', escaped @ (b'\\' | b'"' | b'$'), rest @ ..] => {
                    value.push(*escaped);
                    self.0 = rest;
                }
                [b'$', b'{', rest @ ..] => {
                    self.0 = rest;
                    self.variable(value)?;
                }
                [b, rest @ ..] => {
                    value.push(*b);
                    self.0 = rest;
                }
            }
        }
    }

    /// The rest of `${name}`: the environment variable, or nothing.
    fn variable(&mut self, value: &mut Vec<u8>) -> Option<()> {
        let name = self.take_while(|b| b != b'}' && b != b'"' && !is_line_end(b));
        self.0 = self.0.strip_prefix(b"}")?;
        if !name.is_empty()
            && !name.contains(&b'=')
            && let Some(text) = std::env::var_os(&*String::from_utf8_lossy(name))
        {
            value.extend_from_slice(text.as_encoded_bytes());
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    /// Recorded from PHP 8.4.27; `None` is `false`.
    #[rstest]
    #[case(r#"a="x\\y""#, Some(r"x\y"))]
    #[case(r#"a="x\"y""#, Some(r#"x"y"#))]
    #[case(r#"a="x\ny""#, Some(r"x\ny"))]
    #[case(r#"a="\${b}""#, Some("${b}"))]
    #[case(r#"a="x\$y""#, Some("x$y"))]
    #[case(r#"a="x\'y""#, Some(r"x\'y"))]
    #[case(r#"a="x\"""#, Some("x\""))]
    #[case("a=\"x\\\"\"\"\ny\"", Some("x\"\ny"))]
    #[case("a=\"x\\\r\ny\"", Some("x\\\r\ny"))]
    #[case(r#"a="x\\\"y""#, Some(r#"x\"y"#))]
    #[case(r#"a="\""#, Some(r"\"))]
    #[case(r#"a="x"#, None)]
    #[case("a='l1\nl2'", Some("l1\nl2"))]
    #[case("a='x", None)]
    #[case(r"a='x\\y'", Some(r"x\\y"))]
    #[case(r#"a="x" y "z""#, Some("xyz"))]
    #[case(r#"a=y  z "q""#, Some("y  zq"))]
    #[case("a='x' y", Some("x y"))]
    #[case(r##"a="x"#y"##, Some("x#y"))]
    #[case(r#"a="x"=y"#, None)]
    #[case(r#"a="x" ("#, None)]
    #[case(r#"a="{x}|&~!()^""#, Some("{x}|&~!()^"))]
    #[case(r#"a=true "x""#, None)]
    #[case(r#"a="x"true"#, None)]
    #[case("a=null x", None)]
    #[case("a=null", Some(""))]
    #[case("a=On ; c", Some("1"))]
    #[case("a=y$z", Some("y$z"))]
    #[case(r#"a="x${PHP2RUST_NOT_SET}$$""#, Some("x$$"))]
    #[case("a=${PHP2RUST_NOT_SET}x", Some("x"))]
    #[case(r#"a="${HV""#, None)]
    #[case("a=\"x\"\n\"y\"", None)]
    fn values(#[case] ini: &str, #[case] expected: Option<&str>) {
        let result = parse_ini(ini.as_bytes());

        let expected = expected.map(|value| {
            let mut array = PhpArray::new();
            array.insert("a", Value::from(value));
            array
        });
        assert_eq!(expected, result);
    }

    #[rstest]
    #[case("a=\"x\\\"\nb=\"y\"", &[("a", "x\\"), ("b", "y")])]
    #[case("a=\"x\"\rb=1", &[("a", "x"), ("b", "1")])]
    #[case("; c\rb=1", &[("b", "1")])]
    #[case("a\na b\nb=1", &[("b", "1")])]
    fn lines(#[case] ini: &str, #[case] expected: &[(&str, &str)]) {
        let mut array = PhpArray::new();
        for (key, value) in expected {
            array.insert(*key, Value::from(*value));
        }

        assert_eq!(Some(array), parse_ini(ini.as_bytes()));
    }
}
