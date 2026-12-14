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
use std::sync::LazyLock;

use email_validator::EmailValidator;
use email_validator::validation::{MessageIdValidation, RfcValidation};
use php_pcre::Pcre;

use crate::encoder::{AddressEncoderInterface, IdnAddressEncoder};
use crate::exception::{Class, Error, Result};

/// `Address::class`.
pub const CLASS: &str = "Symfony\\Component\\Mime\\Address";

/// `FROM_STRING_PATTERN`: `Name <email@address.com>`, anything between
/// the first `<` and the last `>` being the address.
static FROM_STRING_PATTERN: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(b"~(?<displayName>[^<]*)<(?<addrSpec>.*)>[^>]*~").ok());

/// `Address`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Address {
    address: Vec<u8>,
    name: Vec<u8>,
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Address")
            .field("address", &String::from_utf8_lossy(&self.address))
            .field("name", &String::from_utf8_lossy(&self.name))
            .finish()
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
        Self { address, name }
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
                    "Email \"{}\" does not comply with addr-spec of RFC 2822.",
                    String::from_utf8_lossy(raw)
                ),
            ));
        }

        Ok(Self { address, name })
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

/// `isValidAddrSpec()`: the Message-ID check (which takes an unquoted
/// `@` in the local part), then, with a second `@`, the RFC check of the
/// address or of its local part before an example domain.
fn is_valid_addr_spec(address: &[u8]) -> bool {
    let mut validator = EmailValidator::new();
    if !validator.is_valid(address, &mut MessageIdValidation::new()) {
        return false;
    }
    #[expect(
        clippy::naive_bytecount,
        reason = "addresses are short; no bytecount dependency"
    )]
    let ats = address.iter().filter(|&&b| b == b'@').count();
    if ats < 2 || validator.is_valid(address, &mut RfcValidation::new()) {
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
