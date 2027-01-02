//! Port of Symfony\Component\WebLink\HttpHeaderParser.php: the links of
//! HTTP `Link` headers. Only the first `rel` parameter of a link is read;
//! the quoted pairs of a quoted value are unescaped, a parameter without a
//! value is `true`, and a parameter seen again becomes a list of its
//! values.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link HttpHeaderParser.php

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::{Groups, Pcre};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::generic_link_provider::GenericLinkProvider;
use crate::link::Link;

/// Each link entry: `<...>; param1=...; param2=...`.
static LINK_PATTERN: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(br##"/<([^>]*)>\s*((?:\s*;\s*[a-zA-Z0-9!#$%&'*+\-.^_`|~]+(?:\s*=\s*(?:"(?:[^"\\]|\\.)*"|[^";,\s]+))?)*)/"##)
        .ok()
});

/// The parameters: `; key[=value]`.
static PARAM_PATTERN: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(
        br##"/;\s*([a-zA-Z0-9!#$%&'*+\-.^_`|~]+)(?:\s*=\s*(?:"((?:[^"\\]|\\.)*)"|([^";,\s]+)))?/"##,
    )
    .ok()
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

/// The text of group `n`; `None` for a group that did not take part.
fn matched<'a>(subject: &'a [u8], groups: &Groups, n: usize) -> Option<&'a [u8]> {
    let (start, end) = groups.get(n).copied().flatten()?;
    subject.get(start..end)
}

/// The text of group `n`; `''` for a group that did not take part.
fn group<'a>(subject: &'a [u8], groups: &Groups, n: usize) -> &'a [u8] {
    matched(subject, groups, n).unwrap_or_default()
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
        let mut links = Vec::new();

        for link_match in match_all(&LINK_PATTERN, &headers) {
            let href = group(&headers, &link_match, 1);
            let attributes_string = group(&headers, &link_match, 2);

            let mut attributes = PhpArray::new();
            let mut seen = HashSet::new();
            let mut rels: Option<Vec<String>> = None;
            for pm in match_all(&PARAM_PATTERN, attributes_string) {
                // Parameter names are case-insensitive, see https://www.rfc-editor.org/rfc/rfc8288#appendix-B.3
                let key = group(attributes_string, &pm, 1).to_ascii_lowercase();
                let value = if let Some(quoted) = matched(attributes_string, &pm, 2) {
                    Value::String(PhpString::from(unescape(quoted)))
                } else if let Some(plain) = matched(attributes_string, &pm, 3) {
                    Value::String(PhpString::from(plain))
                } else {
                    Value::Bool(true)
                };

                if key == b"rel" {
                    // Relation types are case-insensitive, see https://www.rfc-editor.org/rfc/rfc8288#appendix-B.2
                    rels.get_or_insert_with(|| match &value {
                        Value::String(value) => value
                            .as_bytes()
                            .to_ascii_lowercase()
                            .split(|b| b.is_ascii_whitespace() || *b == 0x0b)
                            .filter(|rel| !rel.is_empty() && seen.insert(rel.to_vec()))
                            .map(|rel| String::from_utf8_lossy(rel).into_owned())
                            .collect(),
                        _ => Vec::new(),
                    });
                    continue;
                }
                let key = Key::from_bytes(&key);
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

            links.push(Arc::new(Link::from_parts(
                String::from_utf8_lossy(href).into_owned(),
                rels.unwrap_or_default(),
                attributes,
            )));
        }

        GenericLinkProvider::from_new_links(links)
    }
}

/// `preg_replace('/\\\\(.)/s', '$1', $value)`: each quoted pair gives its
/// second byte; a final lone backslash stays.
fn unescape(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.iter().copied();
    while let Some(b) = bytes.next() {
        out.push(if b == b'\\' {
            bytes.next().unwrap_or(b)
        } else {
            b
        });
    }
    out
}
