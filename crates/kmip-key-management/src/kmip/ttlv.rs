//! Port of Symfony\Component\KeyManagement\Bridge\Kmip\Kmip\Ttlv.php.
//!
//! The items of KMIP messages: a tag of three bytes that names the field,
//! a byte for the type, four bytes for the length of the value, and the
//! value. An item begins at a multiple of eight bytes. The padding of a
//! structure's items counts in the length of the structure; the padding of
//! any other value does not count.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kmip-key-management Kmip/Ttlv.php

use std::{fmt, str};

use symfony_key_management::exception::{Result, runtime};

use crate::kmip::failure::frame_too_large;
use crate::kmip::protocol_version::ProtocolVersion;

/// The largest frame that the bridge accepts, in bytes.
pub const MAX_FRAME: usize = 16 * 1024 * 1024;
pub const STRUCTURE: u8 = 1;
pub const INTEGER: u8 = 2;
pub const LONG_INTEGER: u8 = 3;
pub const BIG_INTEGER: u8 = 4;
pub const ENUMERATION: u8 = 5;
pub const BOOLEAN: u8 = 6;
pub const TEXT: u8 = 7;
pub const BYTES: u8 = 8;
pub const DATE_TIME: u8 = 9;
pub const INTERVAL: u8 = 10;
/// Signed microseconds since the Unix epoch, new in KMIP 2.0.
pub const DATE_TIME_EXTENDED: u8 = 11;

const ITEM_HEADER_LENGTH: usize = 8;
const ITEM_ALIGNMENT: usize = 8;
const STANDARD_TAG_PREFIX: u32 = 0x42;
const EXTENSION_TAG_PREFIX: u32 = 0x54;
/// A reserved tag, which names no field.
const UNUSED_TAG: u32 = 0x42_0000;
const INTEGER_LENGTH: usize = 4;
const LONG_INTEGER_LENGTH: usize = 8;

/// `array{tag: int, type: int, value: string}`.
#[derive(Clone, PartialEq, Eq)]
pub struct Item {
    pub tag: u32,
    pub kind: u8,
    pub value: Vec<u8>,
}

/// The value can be a plaintext: only its length is shown.
impl fmt::Debug for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Item")
            .field("tag", &format_args!("0x{:X}", self.tag))
            .field("kind", &self.kind)
            .field("length", &self.value.len())
            .finish()
    }
}

impl Item {
    /// `['tag' => $tag, 'type' => $kind, 'value' => $value]`.
    pub fn new(tag: u32, kind: u8, value: impl Into<Vec<u8>>) -> Self {
        Self {
            tag,
            kind,
            value: value.into(),
        }
    }
}

/// `int|string $value`: a number, or an unsigned one in hexadecimal
/// (`0x80000002`).
#[derive(Debug, Clone, Copy)]
pub enum Number<'a> {
    Int(i64),
    Hex(&'a str),
}

impl From<i64> for Number<'_> {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl<'a> From<&'a str> for Number<'a> {
    fn from(value: &'a str) -> Self {
        Self::Hex(value)
    }
}

/// The bytes that fill up a value of `length` bytes.
const fn padding(length: usize) -> usize {
    (ITEM_ALIGNMENT - length % ITEM_ALIGNMENT) % ITEM_ALIGNMENT
}

/// `Ttlv::encode($tag, $type, $value)`.
///
/// # Errors
///
/// `FrameTooLarge` for a value that does not fit in one frame.
pub fn encode(tag: u32, kind: u8, value: &[u8]) -> Result<Vec<u8>> {
    let length = u32::try_from(value.len())
        .ok()
        .filter(|_| value.len() <= MAX_FRAME - ITEM_HEADER_LENGTH)
        .ok_or_else(|| frame_too_large("KMIP item exceeds the maximum frame size."))?;
    let mut item = Vec::with_capacity(ITEM_HEADER_LENGTH + value.len() + ITEM_ALIGNMENT);
    item.extend_from_slice(&tag.to_be_bytes()[1..]);
    item.push(kind);
    item.extend_from_slice(&length.to_be_bytes());
    item.extend_from_slice(value);
    item.resize(item.len() + padding(value.len()), 0);
    Ok(item)
}

/// `Ttlv::structure($tag, $children)`: the children are encoded items.
///
/// # Errors
///
/// `FrameTooLarge` for a value that does not fit in one frame.
pub fn structure(tag: u32, children: &[u8]) -> Result<Vec<u8>> {
    encode(tag, STRUCTURE, children)
}

/// `Ttlv::integer($tag, $value, $type)`: a signed Integer, or an unsigned
/// Enumeration or Interval.
///
/// # Errors
///
/// `RuntimeException` for a value that the type cannot hold.
pub fn integer<'a>(tag: u32, value: impl Into<Number<'a>>, kind: u8) -> Result<Vec<u8>> {
    let is_unsigned = matches!(kind, ENUMERATION | INTERVAL);
    let bytes = match value.into() {
        Number::Hex(text) => text
            .strip_prefix("0x")
            .filter(|digits| is_unsigned && !digits.starts_with('+'))
            .filter(|digits| digits.len() <= INTEGER_LENGTH * 2)
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(u32::to_be_bytes),
        Number::Int(value) if kind == INTEGER => {
            let value = i32::try_from(value)
                .map_err(|_| runtime("KMIP Integer is outside the signed 32-bit range."))?;
            Some(value.to_be_bytes())
        }
        Number::Int(value) => u32::try_from(value)
            .ok()
            .filter(|_| is_unsigned)
            .map(u32::to_be_bytes),
    };
    let bytes =
        bytes.ok_or_else(|| runtime("KMIP unsigned numeric value is outside the 32-bit range."))?;
    encode(tag, kind, &bytes)
}

/// `Ttlv::text($tag, $value)`.
///
/// # Errors
///
/// `RuntimeException` for a text that is not UTF-8.
pub fn text(tag: u32, value: &[u8]) -> Result<Vec<u8>> {
    if str::from_utf8(value).is_err() {
        return Err(runtime("Invalid KMIP UTF-8 text string."));
    }
    encode(tag, TEXT, value)
}

/// `Ttlv::bytes($tag, $value)`.
///
/// # Errors
///
/// `FrameTooLarge` for a value that does not fit in one frame.
pub fn bytes(tag: u32, value: &[u8]) -> Result<Vec<u8>> {
    encode(tag, BYTES, value)
}

/// A number of four bytes in network byte order.
fn number_at(data: &[u8]) -> Option<u32> {
    let bytes = data.get(..INTEGER_LENGTH)?.try_into().ok()?;
    Some(u32::from_be_bytes(bytes))
}

/// Whether a value of this type can have this length.
const fn is_length(kind: u8, length: usize) -> bool {
    match kind {
        STRUCTURE | BIG_INTEGER => length.is_multiple_of(ITEM_ALIGNMENT),
        INTEGER | ENUMERATION | INTERVAL => length == INTEGER_LENGTH,
        LONG_INTEGER | BOOLEAN | DATE_TIME | DATE_TIME_EXTENDED => length == LONG_INTEGER_LENGTH,
        _ => true,
    }
}

/// The first item of `data` and the bytes that it takes.
fn first_item(data: &[u8], version: ProtocolVersion) -> Result<(Item, usize)> {
    let header = data
        .split_at_checked(ITEM_HEADER_LENGTH)
        .and_then(|(header, rest)| {
            let length = number_at(&header[INTEGER_LENGTH..])?;
            Some((number_at(header)?, length, rest))
        });
    let Some((start, length, rest)) = header else {
        return Err(runtime("Truncated KMIP item header."));
    };
    let [.., kind] = start.to_be_bytes();
    let tag = start >> 8;

    let length = usize::try_from(length)
        .ok()
        .filter(|&length| length <= MAX_FRAME - ITEM_HEADER_LENGTH)
        .filter(|&length| length + padding(length) <= rest.len())
        .ok_or_else(|| runtime("Invalid KMIP item length or padding."))?;
    let last_kind = if version == ProtocolVersion::Version14 {
        INTERVAL
    } else {
        DATE_TIME_EXTENDED
    };
    if !matches!(tag >> 16, STANDARD_TAG_PREFIX | EXTENSION_TAG_PREFIX)
        || tag == UNUSED_TAG
        || !(STRUCTURE..=last_kind).contains(&kind)
    {
        return Err(runtime("Invalid KMIP tag or type."));
    }
    if !is_length(kind, length) {
        return Err(runtime("Invalid KMIP item length."));
    }
    let value = &rest[..length];
    if kind == BOOLEAN && !matches!(value, [0, 0, 0, 0, 0, 0, 0, 0 | 1]) {
        return Err(runtime("Invalid KMIP Boolean value."));
    }
    if kind == TEXT && str::from_utf8(value).is_err() {
        return Err(runtime("Invalid KMIP UTF-8 text string."));
    }
    let size = ITEM_HEADER_LENGTH + length + padding(length);
    Ok((Item::new(tag, kind, value), size))
}

/// `Ttlv::items($data, $version)`: the items that follow one another in
/// `data`.
///
/// # Errors
///
/// `RuntimeException` for data that is not a sequence of items.
pub fn items(mut data: &[u8], version: ProtocolVersion) -> Result<Vec<Item>> {
    let mut items = Vec::new();
    while !data.is_empty() {
        let (item, size) = first_item(data, version)?;
        items.push(item);
        data = &data[size..];
    }
    Ok(items)
}

/// `Ttlv::requireType($item, $tag, $type)`: the value.
///
/// # Errors
///
/// `RuntimeException` for another tag or type.
pub fn require_type(item: &Item, tag: u32, kind: u8) -> Result<&[u8]> {
    if item.tag != tag || item.kind != kind {
        return Err(runtime("Unexpected KMIP tag or type."));
    }
    Ok(&item.value)
}

/// `Ttlv::number($item, $tag, $type)`: a signed Integer, or an unsigned
/// Enumeration or Interval.
///
/// # Errors
///
/// `RuntimeException` for an item that is not such a number.
pub fn number(item: &Item, tag: u32, kind: u8) -> Result<i64> {
    if !matches!(kind, INTEGER | ENUMERATION | INTERVAL) {
        return Err(runtime("Invalid KMIP numeric type."));
    }
    let value: [u8; INTEGER_LENGTH] = require_type(item, tag, kind)?
        .try_into()
        .map_err(|_| runtime("Invalid KMIP numeric field."))?;
    Ok(if kind == INTEGER {
        i64::from(i32::from_be_bytes(value))
    } else {
        i64::from(u32::from_be_bytes(value))
    })
}

/// `Ttlv::children($item, $tag, $version)`: the items of a structure.
///
/// # Errors
///
/// `RuntimeException` for an item that is no such structure.
pub fn children(item: &Item, tag: u32, version: ProtocolVersion) -> Result<Vec<Item>> {
    items(require_type(item, tag, STRUCTURE)?, version)
}
