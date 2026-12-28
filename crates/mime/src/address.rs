//! Port of Symfony\Component\Mime\Address.
//!
//! Addresses and names are byte strings, as PHP's. The addr-spec check is
//! egulias/email-validator's (`MessageIDValidation`, then `RFCValidation`),
//! through php2rust's port of it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Address.php

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

use email_validator::EmailValidator;
use email_validator::validation::{MessageIdValidation, RfcValidation};
use php2rs_compatibility_tools::regex::Pcre;

use crate::encoder::{AddressEncoderInterface, IdnAddressEncoder};
use crate::exception::{Class, Error, Result};

/// `Address::class`.
pub const CLASS: &str = "Symfony\\Component\\Mime\\Address";

/// `FROM_STRING_PATTERN`: `Name <email@address.com>`, anything between
/// the first `<` and the last `>` being the address.
static FROM_STRING_PATTERN: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(b"~(?<displayName>[^<]*)<(?<addrSpec>.*)>[^>]*~").ok());

/// `SIMPLE_ADDR_SPEC_PATTERN`: dot-atoms of letters, digits, `_`, `+` and
/// `-`, with domain labels of up to 30 characters and domains of up to 63
/// characters. All supported versions of egulias/email-validator accept
/// them.
fn is_simple_addr_spec(address: &[u8]) -> bool {
    let mut parts = address.split(|&b| b == b'@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let atom = |atom: &[u8]| {
        !atom.is_empty()
            && atom
                .iter()
                .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-'))
    };
    let label = |label: &[u8]| {
        matches!(label, [first, .., last] if first.is_ascii_alphanumeric() && last.is_ascii_alphanumeric())
            || matches!(label, [only] if only.is_ascii_alphanumeric())
    };
    let mut labels = domain.rsplit(|&b| b == b'.');
    let top = labels.next().unwrap_or_default();
    let mut has_other_labels = false;
    local.len() <= 64
        && domain.len() <= 63
        && local.split(|&b| b == b'.').all(atom)
        && top.first().is_some_and(u8::is_ascii_alphabetic)
        && std::iter::once(top)
            .chain(labels.inspect(|_| has_other_labels = true))
            .all(|l| {
                l.len() <= 30
                    && label(l)
                    && l.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'-')
            })
        && has_other_labels
}

/// `Address`: an addr-spec as defined by RFC 5322 (3.4.1), updated by RFC
/// 6532 for the non-ASCII characters. The transport restrictions of RFC
/// 5321 (the length and the form of the local part) are not enforced.
///
/// A clone is the same PHP object ([`Address::is_same`]); `==` compares the
/// properties, as PHP's `==`.
#[derive(Clone)]
#[expect(clippy::struct_field_names, reason = "upstream's property names")]
pub struct Address {
    address: Vec<u8>,
    name: Vec<u8>,
    /// The object's identity.
    id: u64,
}

impl PartialEq for Address {
    fn eq(&self, other: &Self) -> bool {
        self.address == other.address && self.name == other.name
    }
}

impl Eq for Address {}

impl Hash for Address {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.address.hash(state);
        self.name.hash(state);
    }
}

/// The identity of a new object.
fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Address")
            .field("address", &String::from_utf8_lossy(&self.address))
            .field("name", &String::from_utf8_lossy(&self.name))
            .finish_non_exhaustive()
    }
}

/// PHP's `trim()`.
pub(crate) fn trim(bytes: &[u8]) -> &[u8] {
    trim_chars(bytes, b" \t\n\r\0\x0b")
}

/// `trim($bytes, $chars)`.
pub(crate) fn trim_chars<'a>(bytes: &'a [u8], chars: &[u8]) -> &'a [u8] {
    let start = bytes
        .iter()
        .position(|b| !chars.contains(b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !chars.contains(b))
        .map_or(start, |i| i + 1);
    &bytes[start..end]
}

impl Address {
    /// An address made from stored properties, as `unserialize()` restores
    /// it (no check).
    pub(crate) fn from_raw(address: Vec<u8>, name: Vec<u8>) -> Self {
        Self {
            address,
            name,
            id: next_id(),
        }
    }

    /// `$this === $other`: whether both are the same PHP object, so one is
    /// a clone of the other here.
    #[must_use]
    pub const fn is_same(&self, other: &Self) -> bool {
        self.id == other.id
    }

    /// `new Address($address, $name)`.
    pub fn new(address: impl AsRef<[u8]>, name: impl AsRef<[u8]>) -> Result<Self> {
        let raw = address.as_ref();
        let address = trim(raw).to_vec();
        let name: Vec<u8> = name
            .as_ref()
            .iter()
            .copied()
            .filter(|&b| !matches!(b, 0x00..=0x08 | 0x0A..=0x1F | 0x7F))
            .collect();
        let name = trim(&name).to_vec();

        if address.iter().any(|&b| matches!(b, 0x00..=0x1f | 0x7f)) {
            return Err(Error::new(
                Class::InvalidArgument,
                "Email address contains control characters.",
            ));
        }

        if !is_valid_addr_spec(&address) {
            return Err(Error::new(
                Class::RfcCompliance,
                format!(
                    "Email \"{}\" does not comply with addr-spec of RFC 5322.",
                    String::from_utf8_lossy(raw)
                ),
            ));
        }

        Ok(Self::from_raw(address, name))
    }

    /// `getAddress()`.
    pub fn get_address(&self) -> &[u8] {
        &self.address
    }

    /// `getName()`.
    pub fn get_name(&self) -> &[u8] {
        &self.name
    }

    /// `getEncodedAddress()`: the domain IDN-encoded.
    pub fn get_encoded_address(&self) -> Result<Vec<u8>> {
        IdnAddressEncoder.encode_string(&self.address)
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        let name = self.get_encoded_name();
        let address = self.get_encoded_address()?;
        if name.is_empty() || name == b"0" {
            return Ok(address);
        }
        let mut out = name;
        out.extend_from_slice(b" <");
        out.extend_from_slice(&address);
        out.push(b'>');
        Ok(out)
    }

    /// `getEncodedName()`: the name as a quoted string, `"` and `\`
    /// escaped.
    pub fn get_encoded_name(&self) -> Vec<u8> {
        if self.name.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.name.len() + 2);
        out.push(b'"');
        for &b in &self.name {
            if b == b'"' || b == b'\\' {
                out.push(b'\\');
            }
            out.push(b);
        }
        out.push(b'"');
        out
    }

    /// `Address::create($address)` of a string (of an `Address`, PHP
    /// gives it back: [`AddressArg`]).
    pub fn create(address: impl Into<AddressArg>) -> Result<Self> {
        let address = match address.into() {
            AddressArg::Address(address) => return Ok(address),
            AddressArg::String(string) => string,
        };
        if !address.contains(&b'<') {
            return Self::new(&address, b"");
        }
        if let Some((display_name, addr_spec)) = quoted_display_name(&address) {
            return Self::new(addr_spec, display_name);
        }
        let captures = FROM_STRING_PATTERN
            .as_ref()
            .and_then(|pattern| pattern.captures_from(&address, 0).ok().flatten());
        let group = |i: usize| {
            captures
                .as_ref()
                .and_then(|c| c.get(i).copied().flatten())
                .map(|(start, end)| &address[start..end])
        };
        match (group(1), group(2)) {
            (Some(display_name), Some(addr_spec)) => {
                // an addr-spec can hold "<" and ">" in a quoted string, a comment or a domain-literal, but never ends with ">"
                let end = address
                    .iter()
                    .rfind(|b| !b" \t\n\r\0\x0b".contains(b))
                    .copied();
                if end != Some(b'>') && count_ats(&address) != count_ats(addr_spec) {
                    return Self::new(&address, b"");
                }
                Self::new(addr_spec, trim_chars(display_name, b" '\""))
            }
            _ => Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "Could not parse \"{}\" to a \"{CLASS}\" instance.",
                    String::from_utf8_lossy(&address)
                ),
            )),
        }
    }

    /// `Address::createArray($addresses)`.
    pub fn create_array<T: Into<AddressArg>>(
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<Vec<Self>> {
        addresses.into_iter().map(Self::create).collect()
    }

    /// `hasUnicodeLocalpart()`: a byte above 0x7F before an `@`.
    pub fn has_unicode_localpart(&self) -> bool {
        match self.address.iter().rposition(|&b| b == b'@') {
            Some(at) => self.address[..at].iter().any(|&b| b >= 0x80),
            None => false,
        }
    }
}

/// `Address|string`, as `Address::create()` takes it.
#[derive(Debug, Clone)]
pub enum AddressArg {
    Address(Address),
    String(Vec<u8>),
}

impl From<Address> for AddressArg {
    fn from(address: Address) -> Self {
        Self::Address(address)
    }
}

impl From<&Address> for AddressArg {
    fn from(address: &Address) -> Self {
        Self::Address(address.clone())
    }
}

impl From<&str> for AddressArg {
    fn from(string: &str) -> Self {
        Self::String(string.as_bytes().to_vec())
    }
}

impl From<String> for AddressArg {
    fn from(string: String) -> Self {
        Self::String(string.into_bytes())
    }
}

impl From<&[u8]> for AddressArg {
    fn from(string: &[u8]) -> Self {
        Self::String(string.to_vec())
    }
}

impl From<Vec<u8>> for AddressArg {
    fn from(string: Vec<u8>) -> Self {
        Self::String(string)
    }
}

#[expect(
    clippy::naive_bytecount,
    reason = "addresses are short; no bytecount dependency"
)]
fn count_ats(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| b == b'@').count()
}

/// The end of a text in `close` that starts after `i`, where a backslash
/// takes the next character (`.`) with it and the bytes of `stop` cannot
/// be: `(?:[^...\\]++|\\.)*+` and `close`.
fn delimited(s: &[u8], mut i: usize, close: u8, stop: &[u8]) -> Option<usize> {
    loop {
        match *s.get(i)? {
            b if b == close => return Some(i + 1),
            b'\\' if s.get(i + 1).is_some_and(|&b| b != b'\n') => i += 2,
            b if b == b'\\' || stop.contains(&b) => return None,
            _ => i += 1,
        }
    }
}

/// `"displayName" <addrSpec>`, as `toString()` writes it: the name
/// without its quotes and its `\"` and `\\` escapes, and the text up to
/// the last `>` of the line.
fn quoted_display_name(address: &[u8]) -> Option<(Vec<u8>, &[u8])> {
    let is_space = |b: &u8| matches!(b, b'\t'..=b'\r' | b' ');
    let start = address.iter().position(|b| !is_space(b))?;
    if address[start] != b'"' {
        return None;
    }
    let end = delimited(address, start + 1, b'"', b"")?;
    let rest = &address[end..];
    let rest = &rest[rest.iter().position(|b| !is_space(b))?..];
    let line = rest.strip_prefix(b"<")?.split(|&b| b == b'\n').next()?;
    let addr_spec = &line[..line.iter().rposition(|&b| b == b'>')?];

    let mut name = Vec::with_capacity(end - start);
    let mut quoted = address[start + 1..end - 1].iter().copied().peekable();
    while let Some(b) = quoted.next() {
        let escaped = quoted.next_if(|&next| b == b'\\' && matches!(next, b'"' | b'\\'));
        name.push(escaped.unwrap_or(b));
    }
    Some((name, addr_spec))
}

/// `ADDR_SPEC_STRUCTURE_PATTERN`: the specials of RFC 5322 (3.2.3) other
/// than "." and the "@" separator can only appear in quoted strings,
/// comments and a domain-literal.
fn has_addr_spec_structure(address: &[u8]) -> bool {
    let comment = |i: usize| delimited(address, i + 1, b')', b"(");
    // what can be repeated in each part, from `i`: possessive in the pattern
    let run = |mut i: usize, quoted: bool, text: &dyn Fn(u8) -> bool| {
        while let Some(&b) = address.get(i) {
            let end = match b {
                b'"' if quoted => delimited(address, i + 1, b'"', b""),
                b'(' => comment(i),
                b if text(b) => Some(i + 1),
                _ => None,
            };
            let Some(end) = end else { break };
            i = end;
        }
        i
    };
    let is_text = |b: u8| !b"\"()<>[]@,;:\\".contains(&b);
    let at = run(0, true, &is_text);
    if at == 0 || address.get(at) != Some(&b'@') {
        return false;
    }
    let domain = at + 1;
    if domain < address.len() && run(domain, false, &is_text) == address.len() {
        return true;
    }
    let is_space = |b: u8| b == b' ';
    let literal = run(domain, false, &is_space);
    if address.get(literal) != Some(&b'[') {
        return false;
    }
    delimited(address, literal + 1, b']', b"[\\")
        .is_some_and(|end| run(end, false, &is_space) == address.len())
}

/// `isValidAddrSpec()`: the structure, the Message-ID check (which takes an unquoted
/// `@` in the local part), then, with a second `@`, the RFC check of the
/// address or of its local part before an example domain.
fn is_valid_addr_spec(address: &[u8]) -> bool {
    // the validator parses addresses one character at a time, which makes it the main cost of building simple emails
    if is_simple_addr_spec(address) {
        return true;
    }
    if !has_addr_spec_structure(address) {
        return false;
    }
    let mut validator = EmailValidator::new();
    if !validator.is_valid(address, &mut MessageIdValidation::new()) {
        return false;
    }
    if count_ats(address) < 2 || validator.is_valid(address, &mut RfcValidation::new()) {
        return true;
    }
    let at = address
        .iter()
        .rposition(|&b| b == b'@')
        .unwrap_or(address.len());
    let mut local = address[..at].to_vec();
    local.extend_from_slice(b"@example.com");
    validator.is_valid(&local, &mut RfcValidation::new())
}
