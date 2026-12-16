//! Search filters: the RFC 4515 string form, encoded as the RFC 4511
//! `Filter` choice. A filter without outer parentheses (`cn=foo`) is
//! taken as if it had them, as the C library does.
//!
//! Upstream: none

use super::ber::{OCTET_STRING, SEQUENCE, constructed, octets};

/// A filter string that is not valid: the client's `Bad search filter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadFilter;

/// The BER encoding of a filter string.
///
/// # Errors
///
/// [`BadFilter`] for a string that is not a filter.
pub fn encode(filter: &str) -> Result<Vec<u8>, BadFilter> {
    let trimmed = filter.trim();
    let wrapped;
    let text = if trimmed.starts_with('(') {
        trimmed
    } else {
        wrapped = format!("({trimmed})");
        wrapped.as_str()
    };
    let mut parser = Parser {
        bytes: text.as_bytes(),
        position: 0,
    };
    let encoded = parser.filter()?;
    if parser.position != parser.bytes.len() {
        return Err(BadFilter);
    }
    Ok(encoded)
}

struct Parser<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.position).copied()
    }

    fn expect(&mut self, byte: u8) -> Result<(), BadFilter> {
        if self.peek() == Some(byte) {
            self.position += 1;
            Ok(())
        } else {
            Err(BadFilter)
        }
    }

    fn filter(&mut self) -> Result<Vec<u8>, BadFilter> {
        self.expect(b'(')?;
        let encoded = match self.peek() {
            Some(b'&') => {
                self.position += 1;
                constructed(0xA0, &self.list()?)
            }
            Some(b'|') => {
                self.position += 1;
                constructed(0xA1, &self.list()?)
            }
            Some(b'!') => {
                self.position += 1;
                let inner = self.filter()?;
                constructed(0xA2, &[inner])
            }
            _ => self.item()?,
        };
        self.expect(b')')?;
        Ok(encoded)
    }

    fn list(&mut self) -> Result<Vec<Vec<u8>>, BadFilter> {
        let mut filters = Vec::new();
        while self.peek() == Some(b'(') {
            filters.push(self.filter()?);
        }
        if filters.is_empty() {
            return Err(BadFilter);
        }
        Ok(filters)
    }

    /// The text up to the closing parenthesis of the item.
    fn item(&mut self) -> Result<Vec<u8>, BadFilter> {
        let start = self.position;
        while let Some(byte) = self.peek() {
            if byte == b')' {
                break;
            }
            if byte == b'(' {
                return Err(BadFilter);
            }
            self.position += 1;
        }
        let item = &self.bytes[start..self.position];
        let equals = item.iter().position(|b| *b == b'=').ok_or(BadFilter)?;
        let (left, value) = (&item[..equals], &item[equals + 1..]);
        if let Some(attribute) = left.strip_suffix(b"~") {
            return Ok(assertion(0xA8, attribute, value)?);
        }
        if let Some(attribute) = left.strip_suffix(b">") {
            return Ok(assertion(0xA5, attribute, value)?);
        }
        if let Some(attribute) = left.strip_suffix(b"<") {
            return Ok(assertion(0xA6, attribute, value)?);
        }
        if let Some(rule) = left.strip_suffix(b":") {
            return extensible(rule, value);
        }
        check_attribute(left)?;
        if value == b"*" {
            return Ok(octets(0x87, left));
        }
        if value.contains(&b'*') {
            return substrings(left, value);
        }
        assertion(0xA3, left, value)
    }
}

fn check_attribute(attribute: &[u8]) -> Result<(), BadFilter> {
    let valid = !attribute.is_empty()
        && attribute
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b';' | b'_'));
    if valid { Ok(()) } else { Err(BadFilter) }
}

/// An `AttributeValueAssertion` under `tag`.
fn assertion(tag: u8, attribute: &[u8], value: &[u8]) -> Result<Vec<u8>, BadFilter> {
    check_attribute(attribute)?;
    Ok(constructed(
        tag,
        &[
            octets(OCTET_STRING, attribute),
            octets(OCTET_STRING, &unescape(value)?),
        ],
    ))
}

/// `attr=initial*any*final`.
fn substrings(attribute: &[u8], value: &[u8]) -> Result<Vec<u8>, BadFilter> {
    let parts: Vec<&[u8]> = value.split(|b| *b == b'*').collect();
    let last = parts.len() - 1;
    let mut encoded = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        let tag = match index {
            0 => 0x80,
            i if i == last => 0x82,
            _ => 0x81,
        };
        encoded.push(octets(tag, &unescape(part)?));
    }
    Ok(constructed(
        0xA4,
        &[
            octets(OCTET_STRING, attribute),
            constructed(SEQUENCE, &encoded),
        ],
    ))
}

/// `attr:dn:rule:=value`, `attr:=value`, `:rule:=value`.
fn extensible(left: &[u8], value: &[u8]) -> Result<Vec<u8>, BadFilter> {
    let mut parts = left.split(|b| *b == b':');
    let attribute = parts.next().unwrap_or_default();
    let mut dn = false;
    let mut rule: Option<&[u8]> = None;
    for part in parts {
        if part.eq_ignore_ascii_case(b"dn") {
            dn = true;
        } else if rule.is_none() && !part.is_empty() {
            rule = Some(part);
        } else {
            return Err(BadFilter);
        }
    }
    if attribute.is_empty() && rule.is_none() {
        return Err(BadFilter);
    }
    let mut encoded = Vec::new();
    if let Some(rule) = rule {
        check_attribute(rule)?;
        encoded.push(octets(0x81, rule));
    }
    if !attribute.is_empty() {
        check_attribute(attribute)?;
        encoded.push(octets(0x82, attribute));
    }
    encoded.push(octets(0x83, &unescape(value)?));
    if dn {
        encoded.push(vec![0x84, 0x01, 0xFF]);
    }
    Ok(constructed(0xA9, &encoded))
}

/// The value with its `\XX` escapes decoded.
fn unescape(value: &[u8]) -> Result<Vec<u8>, BadFilter> {
    let mut out = Vec::with_capacity(value.len());
    let mut index = 0;
    while index < value.len() {
        let byte = value[index];
        if byte == b'\\' {
            let high = value.get(index + 1).and_then(|b| hex(*b));
            let low = value.get(index + 2).and_then(|b| hex(*b));
            let (Some(high), Some(low)) = (high, low) else {
                return Err(BadFilter);
            };
            out.push((high << 4) | low);
            index += 3;
        } else {
            out.push(byte);
            index += 1;
        }
    }
    Ok(out)
}

const fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
