//! Port of Symfony\Component\WebLink\LinkTemplateHeaderParser.php: the links
//! of HTTP `Link-Template` headers (RFC 9652). As RFC 9651 says for
//! structured fields, a header value that cannot be parsed is ignored as a
//! whole and gives no links.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link LinkTemplateHeaderParser.php

use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Value};

use crate::generic_link_provider::GenericLinkProvider;
use crate::link::Link;

/// `LinkTemplateHeaderParser`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LinkTemplateHeaderParser;

impl LinkTemplateHeaderParser {
    /// `new LinkTemplateHeaderParser()`.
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
        let input = headers
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<_>>()
            .join(&b", "[..]);
        let mut cursor = Cursor {
            input: &input,
            offset: 0,
        };
        GenericLinkProvider::from_new_links(cursor.list().unwrap_or_default())
    }
}

/// The place in the header. Its methods give `None` where upstream throws the
/// `InvalidArgumentException` that `parse()` catches.
struct Cursor<'a> {
    input: &'a [u8],
    offset: usize,
}

impl Cursor<'_> {
    fn peek(&self) -> Option<u8> {
        self.input.get(self.offset).copied()
    }

    /// `$input[$offset++]`.
    fn next(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.offset += 1;
        Some(byte)
    }

    /// Goes past `byte` when it is here.
    fn take(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.offset += usize::from(found);
        found
    }

    /// Goes past the bytes that `accept` takes, and gives them.
    fn take_while(&mut self, accept: impl Fn(u8) -> bool) -> &[u8] {
        let start = self.offset;
        while self.peek().is_some_and(&accept) {
            self.offset += 1;
        }
        self.input.get(start..self.offset).unwrap_or_default()
    }

    /// `parseList($input)`.
    fn list(&mut self) -> Option<Vec<Arc<Link>>> {
        let mut links = Vec::new();
        self.take_while(|b| b == b' ');
        if self.peek().is_none() {
            return Some(links);
        }

        loop {
            let href = match self.peek()? {
                b'"' => self.string()?,
                b'%' => self.display_string()?,
                _ => return None,
            };

            let mut attributes = self.parameters()?;
            let rels = match attributes.remove(&Key::from("rel")) {
                Some(Value::String(rel)) => relations(rel.as_bytes()),
                _ => Vec::new(),
            };
            links.push(Arc::new(Link::from_parts(
                String::from_utf8_lossy(&href).into_owned(),
                rels,
                attributes,
            )));

            self.take_while(|b| matches!(b, b' ' | b'\t'));
            if self.peek().is_none() {
                return Some(links);
            }
            if !self.take(b',') {
                return None;
            }
            self.take_while(|b| matches!(b, b' ' | b'\t'));
            // no trailing comma
            self.peek()?;
        }
    }

    /// `parseParameters($input, $offset)`: of a repeated parameter, the last
    /// value counts.
    fn parameters(&mut self) -> Option<PhpArray> {
        let mut parameters = PhpArray::new();
        while self.take(b';') {
            self.take_while(|b| b == b' ');
            if !self
                .peek()
                .is_some_and(|b| b.is_ascii_lowercase() || b == b'*')
            {
                return None;
            }
            let key = Key::from_bytes(self.take_while(|b| {
                b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'_' | b'.' | b'*' | b'-')
            }));
            let value = if self.take(b'=') {
                self.bare_item()?
            } else {
                Value::Bool(true)
            };
            parameters.insert(key, value);
        }
        Some(parameters)
    }

    /// `parseBareItem($input, $offset)`.
    fn bare_item(&mut self) -> Option<Value> {
        let string = |bytes: Vec<u8>| Value::String(PhpString::from(bytes));
        match self.peek()? {
            b'"' => self.string().map(string),
            b'%' => self.display_string().map(string),
            b'?' => self.boolean().map(Value::Bool),
            b'-' | b'0'..=b'9' => self.number(),
            b'*' | b'a'..=b'z' | b'A'..=b'Z' => Some(string(
                self.take_while(|b| {
                    b.is_ascii_alphanumeric() || b":/!#$%&'*+.^_`|~-".contains(&b)
                })
                .to_vec(),
            )),
            _ => None,
        }
    }

    /// `parseString($input, $offset)`.
    fn string(&mut self) -> Option<Vec<u8>> {
        self.offset += 1;
        let mut output = Vec::new();
        loop {
            match self.next()? {
                b'\\' => match self.next()? {
                    next @ (b'"' | b'\\') => output.push(next),
                    _ => return None,
                },
                b'"' => return Some(output),
                byte @ 0x20..=0x7e => output.push(byte),
                _ => return None,
            }
        }
    }

    /// `parseDisplayString($input, $offset)`.
    fn display_string(&mut self) -> Option<Vec<u8>> {
        if !(self.take(b'%') && self.take(b'"')) {
            return None;
        }
        let mut output = Vec::new();
        loop {
            match self.next()? {
                b'%' => {
                    let high = lower_hex(self.next()?)?;
                    let low = lower_hex(self.next()?)?;
                    output.push(high << 4 | low);
                }
                b'"' => return std::str::from_utf8(&output).is_ok().then_some(output),
                byte @ 0x20..=0x7e => output.push(byte),
                _ => return None,
            }
        }
    }

    /// `parseBoolean($input, $offset)`.
    fn boolean(&mut self) -> Option<bool> {
        self.offset += 1;
        match self.next()? {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }

    /// `parseNumber($input, $offset)`: an integer of up to 15 digits, or a
    /// decimal of up to 12 digits with up to 3 after the point.
    fn number(&mut self) -> Option<Value> {
        let start = self.offset;
        self.take(b'-');
        let integer = self.take_while(|b| b.is_ascii_digit()).len();
        let fraction = if self.take(b'.') {
            Some(self.take_while(|b| b.is_ascii_digit()).len())
        } else {
            None
        };
        if self.peek() == Some(b'.') {
            return None;
        }
        let text = std::str::from_utf8(self.input.get(start..self.offset)?).ok()?;
        match (integer, fraction) {
            (1..=12, Some(1..=3)) => text.parse().ok().map(Value::Float),
            (1..=15, None) => text.parse().ok().map(Value::Int),
            _ => None,
        }
    }
}

/// The value of a digit of `[0-9a-f]`.
fn lower_hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// `preg_split('/\s+/', $value, 0, \PREG_SPLIT_NO_EMPTY)`, each once.
fn relations(value: &[u8]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    value
        .split(|b| b.is_ascii_whitespace() || *b == 0x0b)
        .filter(|rel| !rel.is_empty() && seen.insert(rel.to_vec()))
        .map(|rel| String::from_utf8_lossy(rel).into_owned())
        .collect()
}
