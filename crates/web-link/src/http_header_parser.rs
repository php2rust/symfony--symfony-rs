//! Port of Symfony\Component\WebLink\HttpHeaderParser.php: the links of
//! HTTP `Link` headers. Only the first `rel` parameter of a link is read;
//! a quoted value is unescaped with `stripcslashes()`, a parameter
//! without a value (or with an empty one) is `true`, and a parameter seen
//! again becomes a list of its values.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link HttpHeaderParser.php

use std::sync::{Arc, LazyLock};

use php_pcre::{Groups, Pcre};
use php_value::{Key, PhpArray, PhpString, Value};

use crate::generic_link_provider::GenericLinkProvider;
use crate::link::Link;

/// Each link entry: `<...>; param1=...; param2=...`.
static LINK_PATTERN: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(br#"/<([^>]*)>\s*((?:\s*;\s*[a-zA-Z0-9\-_]+(?:\s*=\s*(?:"(?:[^"\\]|\\.)*"|[^";,\s]+))?)*)/"#)
        .ok()
});

/// The parameters: `; key[=value]`.
static PARAM_PATTERN: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(br#"/;\s*([a-zA-Z0-9\-_]+)(?:\s*=\s*(?:"((?:[^"\\]|\\.)*)"|([^";,\s]+)))?/"#).ok()
});

/// `HttpHeaderParser`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HttpHeaderParser;

/// `preg_match_all($pattern, $subject, $matches, PREG_SET_ORDER)`; a
/// matching error is no match, as `preg_match_all()`'s `false` is.
fn match_all(pattern: &LazyLock<Option<Pcre>>, subject: &[u8]) -> Vec<Groups> {
    let mut all = Vec::new();
    let Some(pattern) = pattern.as_ref() else {
        return all;
    };
    let mut offset = 0;
    while offset <= subject.len() {
        let Ok(Some(groups)) = pattern.captures_from(subject, offset) else {
            break;
        };
        let Some(Some((start, end))) = groups.first().copied() else {
            break;
        };
        offset = if end > start { end } else { end + 1 };
        all.push(groups);
    }
    all
}

/// The text of group `n`; `''` for a group that did not take part.
fn group<'a>(subject: &'a [u8], groups: &Groups, n: usize) -> &'a [u8] {
    match groups.get(n).copied().flatten() {
        Some((start, end)) => &subject[start..end],
        None => b"",
    }
}

impl HttpHeaderParser {
    /// `new HttpHeaderParser()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `parse($headers)`: the headers are joined with `', '`.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    #[must_use]
    pub fn parse<S: AsRef<[u8]>>(&self, headers: &[S]) -> GenericLinkProvider {
        let headers = headers
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>()
            .join(&b", "[..]);
        let mut links = GenericLinkProvider::default();

        for link_match in match_all(&LINK_PATTERN, &headers) {
            let href = group(&headers, &link_match, 1);
            let attributes_string = group(&headers, &link_match, 2);

            let mut attributes = PhpArray::new();
            let mut rels: Option<Vec<Vec<u8>>> = None;
            for pm in match_all(&PARAM_PATTERN, attributes_string) {
                let key = group(attributes_string, &pm, 1);
                let quoted = group(attributes_string, &pm, 2);
                let plain = group(attributes_string, &pm, 3);
                let value = if !quoted.is_empty() {
                    Value::String(PhpString::from(stripcslashes(quoted)))
                } else if !plain.is_empty() {
                    Value::String(PhpString::from(plain))
                } else {
                    Value::Bool(true)
                };

                if key == b"rel" {
                    rels.get_or_insert_with(|| match &value {
                        Value::String(value) => value
                            .as_bytes()
                            .split(|b| b.is_ascii_whitespace() || *b == 0x0b)
                            .filter(|rel| !rel.is_empty())
                            .map(<[u8]>::to_vec)
                            .collect(),
                        _ => Vec::new(),
                    });
                    continue;
                }
                let key = Key::from_bytes(key);
                match attributes.get_mut(&key) {
                    Some(Value::Array(values)) => {
                        // A list always has a next index.
                        let _ = values.push(value);
                    }
                    Some(existing) => {
                        let first = existing.clone();
                        *existing = Value::Array(PhpArray::list([first, value]));
                    }
                    None => attributes.insert(key, value),
                }
            }

            let mut link = Link::new(None, &String::from_utf8_lossy(href));
            for rel in rels.unwrap_or_default() {
                link = link.with_rel(&String::from_utf8_lossy(&rel));
            }
            for (key, value) in attributes.iter() {
                link = link.with_attribute(&String::from_utf8_lossy(&key.bytes()), value.clone());
            }
            links = links.with_link(Arc::new(link));
        }

        links
    }
}

/// `stripcslashes($string)`: C escapes `\a \b \f \n \r \t \v`, octal
/// (one to three digits, the low byte kept) and hex (`\x` and one or two
/// digits); any other escaped byte stands for itself; a final lone
/// backslash is dropped. Written from PHP's documentation.
fn stripcslashes(s: &[u8]) -> Vec<u8> {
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
                    value = value * 16 + char::from(s[j]).to_digit(16).unwrap_or(0);
                    j += 1;
                }
                out.push(value.to_le_bytes()[0]);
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
                out.push(value.to_le_bytes()[0]);
                i = j;
                continue;
            }
            other => out.push(other),
        }
        i += 1;
    }
    out
}
