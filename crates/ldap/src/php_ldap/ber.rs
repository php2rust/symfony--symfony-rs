//! The Basic Encoding Rules subset that LDAP messages use (RFC 4511
//! section 5.1): definite lengths, single-byte tags.
//!
//! Upstream: none

use std::io::{self, Read};

/// `UNIVERSAL 1` BOOLEAN.
pub const BOOLEAN: u8 = 0x01;
/// `UNIVERSAL 2` INTEGER.
pub const INTEGER: u8 = 0x02;
/// `UNIVERSAL 4` OCTET STRING.
pub const OCTET_STRING: u8 = 0x04;
/// `UNIVERSAL 10` ENUMERATED.
pub const ENUMERATED: u8 = 0x0A;
/// `UNIVERSAL 16` SEQUENCE (constructed).
pub const SEQUENCE: u8 = 0x30;
/// `UNIVERSAL 17` SET (constructed).
pub const SET: u8 = 0x31;

/// One encoded element: its tag byte and its contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The identifier octet (class, constructed bit, tag number).
    pub tag: u8,
    /// The content octets.
    pub content: Vec<u8>,
}

impl Element {
    /// The elements a constructed element holds.
    ///
    /// # Errors
    ///
    /// When the contents are not a list of whole elements.
    pub fn children(&self) -> Result<Vec<Self>, DecodeError> {
        let mut children = Vec::new();
        let mut rest = self.content.as_slice();
        while !rest.is_empty() {
            let (child, used) = decode(rest)?;
            children.push(child);
            rest = &rest[used..];
        }
        Ok(children)
    }

    /// The value of an INTEGER or ENUMERATED element.
    ///
    /// # Errors
    ///
    /// When it has no octets or more than eight.
    pub fn integer(&self) -> Result<i64, DecodeError> {
        if self.content.is_empty() || self.content.len() > 8 {
            return Err(DecodeError);
        }
        let mut value: i64 = if self.content[0] & 0x80 == 0 { 0 } else { -1 };
        for byte in &self.content {
            value = (value << 8) | i64::from(*byte);
        }
        Ok(value)
    }

    /// The value of a BOOLEAN element.
    pub fn boolean(&self) -> bool {
        self.content.iter().any(|b| *b != 0)
    }
}

/// Contents that are not valid BER.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeError;

/// Decodes the element at the start of `data`, with the number of bytes
/// it used.
///
/// # Errors
///
/// When `data` does not start with a whole element.
pub fn decode(data: &[u8]) -> Result<(Element, usize), DecodeError> {
    let (&tag, rest) = data.split_first().ok_or(DecodeError)?;
    let (length, header) = decode_length(rest)?;
    let start = 1 + header;
    let end = start.checked_add(length).ok_or(DecodeError)?;
    let content = data.get(start..end).ok_or(DecodeError)?.to_vec();
    Ok((Element { tag, content }, end))
}

fn decode_length(data: &[u8]) -> Result<(usize, usize), DecodeError> {
    let (&first, rest) = data.split_first().ok_or(DecodeError)?;
    if first & 0x80 == 0 {
        return Ok((usize::from(first), 1));
    }
    let count = usize::from(first & 0x7F);
    if count == 0 || count > 4 {
        return Err(DecodeError);
    }
    let bytes = rest.get(..count).ok_or(DecodeError)?;
    let length = bytes
        .iter()
        .fold(0usize, |length, byte| (length << 8) | usize::from(*byte));
    Ok((length, 1 + count))
}

/// Reads one whole element from a stream.
///
/// # Errors
///
/// What the stream gives, or `InvalidData` for a length that is not
/// valid.
pub fn read_element(reader: &mut impl Read) -> io::Result<Element> {
    let mut tag = [0u8; 1];
    reader.read_exact(&mut tag)?;
    let mut first = [0u8; 1];
    reader.read_exact(&mut first)?;
    let length = if first[0] & 0x80 == 0 {
        usize::from(first[0])
    } else {
        let count = usize::from(first[0] & 0x7F);
        if count == 0 || count > 4 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "BER length"));
        }
        let mut bytes = [0u8; 4];
        reader.read_exact(&mut bytes[..count])?;
        bytes[..count]
            .iter()
            .fold(0usize, |length, byte| (length << 8) | usize::from(*byte))
    };
    let mut content = vec![0u8; length];
    reader.read_exact(&mut content)?;
    Ok(Element {
        tag: tag[0],
        content,
    })
}

/// An element with these contents.
pub fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len() + 6);
    out.push(tag);
    let length = content.len();
    if length < 0x80 {
        // Fits in seven bits.
        out.push(u8::try_from(length).unwrap_or(0));
    } else {
        let bytes = length.to_be_bytes();
        let skip = bytes.iter().take_while(|b| **b == 0).count();
        let used = &bytes[skip..];
        out.push(0x80 | u8::try_from(used.len()).unwrap_or(0));
        out.extend_from_slice(used);
    }
    out.extend_from_slice(content);
    out
}

/// A constructed element of these elements.
pub fn constructed(tag: u8, children: &[Vec<u8>]) -> Vec<u8> {
    tlv(tag, &children.concat())
}

/// An OCTET STRING (or another primitive string tag).
pub fn octets(tag: u8, value: &[u8]) -> Vec<u8> {
    tlv(tag, value)
}

/// An INTEGER or ENUMERATED in its shortest two's-complement form.
pub fn integer(tag: u8, value: i64) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    let mut start = 0;
    while start < 7 {
        let (byte, next) = (bytes[start], bytes[start + 1]);
        if (byte == 0 && next & 0x80 == 0) || (byte == 0xFF && next & 0x80 != 0) {
            start += 1;
        } else {
            break;
        }
    }
    tlv(tag, &bytes[start..])
}

/// A BOOLEAN.
pub fn boolean(value: bool) -> Vec<u8> {
    tlv(BOOLEAN, &[if value { 0xFF } else { 0x00 }])
}
