//! Port of Symfony\Component\Mime\Encoder\QpEncoder,
//! `QpContentEncoder` and `QpMimeHeaderEncoder`.
//!
//! `QpContentEncoder` calls PHP's `quoted_printable_encode()`
//! ([`crate::php::quoted_printable_encode`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Encoder/QpEncoder.php Encoder/QpContentEncoder.php Encoder/QpMimeHeaderEncoder.php

use std::io::Read;
use std::sync::LazyLock;

use php_pcre::Pcre;

use super::{ContentEncoderInterface, EncoderInterface, MimeHeaderEncoderInterface, read_all};
use crate::character_stream::CharacterStream;
use crate::exception::Result;
use crate::php::{quoted_printable_encode, str_replace};

/// `QP_MAP[$byte]`: `=XX`.
fn qp(byte: u8) -> [u8; 3] {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    [
        b'=',
        HEX[usize::from(byte >> 4)],
        HEX[usize::from(byte & 0x0f)],
    ]
}

/// The bytes written as they are (`$safeMap`).
#[derive(Debug, Clone, Copy)]
enum SafeMap {
    /// `QpEncoder::initSafeMap()`: HT, SP and the printable characters
    /// but `=`.
    Body,
    /// `QpMimeHeaderEncoder::initSafeMap()`: letters, digits, SP and
    /// `!*+-/`.
    Header,
}

impl SafeMap {
    fn is_safe(self, byte: u8) -> bool {
        match self {
            Self::Body => matches!(byte, 0x09 | 0x20..=0x3c | 0x3e..=0x7e),
            Self::Header => {
                byte.is_ascii_alphanumeric()
                    || matches!(byte, b' ' | b'!' | b'*' | b'+' | b'-' | b'/')
            }
        }
    }
}

/// PHP's truthiness of a string: neither `''` nor `'0'`.
fn truthy(string: &[u8]) -> bool {
    !(string.is_empty() || string == b"0")
}

/// `strpos($haystack, $needle)`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// `strrpos($haystack, $needle)`.
fn rfind(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).rposition(|w| w == needle)
}

/// `QpEncoder::encodeString()` with a safe map.
fn encode(
    safe: SafeMap,
    string: &[u8],
    charset: Option<&str>,
    first_line_offset: i64,
    max_line_length: i64,
) -> Vec<u8> {
    let max_line_length = if max_line_length > 76 || max_line_length <= 0 {
        76
    } else {
        max_line_length
    };
    let mut this_line_length = max_line_length - first_line_offset;
    let mut lines: Vec<Vec<u8>> = vec![Vec::new()];
    let mut line_len: i64 = 0;
    let mut stream = CharacterStream::new(string, charset);
    while let Some(bytes) = stream.read_bytes(4) {
        let (enc, size) = encode_byte_sequence(safe, &bytes);
        let crlf = find(&enc, b"=0D=0A");
        let new_line_length = line_len + i64::try_from(crlf.unwrap_or(size)).unwrap_or(i64::MAX);
        if lines.last().is_some_and(|line| truthy(line)) && new_line_length >= this_line_length {
            lines.push(Vec::new());
            this_line_length = max_line_length;
            line_len = 0;
        }
        if let Some(line) = lines.last_mut() {
            line.extend_from_slice(&enc);
        }
        if crlf.is_none() {
            line_len += i64::try_from(size).unwrap_or(i64::MAX);
        } else {
            // 6 is the length of '=0D=0A'
            let last = rfind(&enc, b"=0D=0A").unwrap_or(0);
            line_len =
                i64::try_from(size).unwrap_or(i64::MAX) - i64::try_from(last).unwrap_or(0) - 6;
        }
    }
    standardize(&lines.join(&b"=\r\n"[..]))
}

/// `encodeByteSequence()`: the encoded bytes and their length.
fn encode_byte_sequence(safe: SafeMap, bytes: &[u8]) -> (Vec<u8>, usize) {
    let mut ret = Vec::with_capacity(bytes.len() * 3);
    let mut size = 0;
    for &b in bytes {
        if safe.is_safe(b) {
            ret.push(b);
            size += 1;
        } else {
            ret.extend_from_slice(&qp(b));
            size += 3;
        }
    }
    (ret, size)
}

/// `QpEncoder::standardize()`.
fn standardize(string: &[u8]) -> Vec<u8> {
    let mut string = str_replace(
        string,
        &[
            (b"\t=0D=0A", b"=09\r\n"),
            (b" =0D=0A", b"=20\r\n"),
            (b"=0D=0A", b"\r\n"),
        ],
    );
    replace_last_blank(&mut string);
    string
}

/// `match ($string[-1]) { "\x09", "\x20" => substr_replace($string,
/// QP_MAP[...], -1) }`.
fn replace_last_blank(string: &mut Vec<u8>) {
    if let Some(&last @ (b'\t' | b' ')) = string.last() {
        string.pop();
        string.extend_from_slice(&qp(last));
    }
}

/// `QpEncoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct QpEncoder;

impl EncoderInterface for QpEncoder {
    fn encode_string(
        &self,
        string: &[u8],
        charset: Option<&str>,
        first_line_offset: i64,
        max_line_length: i64,
    ) -> Result<Vec<u8>> {
        Ok(encode(
            SafeMap::Body,
            string,
            charset,
            first_line_offset,
            max_line_length,
        ))
    }
}

/// `QpMimeHeaderEncoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct QpMimeHeaderEncoder;

impl EncoderInterface for QpMimeHeaderEncoder {
    fn encode_string(
        &self,
        string: &[u8],
        charset: Option<&str>,
        first_line_offset: i64,
        max_line_length: i64,
    ) -> Result<Vec<u8>> {
        let encoded = encode(
            SafeMap::Header,
            string,
            charset,
            first_line_offset,
            max_line_length,
        );
        Ok(str_replace(
            &encoded,
            &[(b" ", b"_"), (b"=20", b"_"), (b"=\r\n", b"\r\n")],
        ))
    }
}

impl MimeHeaderEncoderInterface for QpMimeHeaderEncoder {
    fn get_name(&self) -> &'static str {
        "Q"
    }
}

/// `~=0D(?!=0A)|(?<!=0D)=0A~`.
static LONE_CR_OR_LF: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(b"~=0D(?!=0A)|(?<!=0D)=0A~").ok());

/// `QpContentEncoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct QpContentEncoder;

impl QpContentEncoder {
    /// `QpContentEncoder::standardize()`.
    fn standardize(string: &[u8]) -> Vec<u8> {
        // transform CR or LF to CRLF
        let string = match LONE_CR_OR_LF.as_ref() {
            Some(pattern) => pattern
                .replace(string, b"=0D=0A")
                .unwrap_or_else(|_| string.to_vec()),
            None => string.to_vec(),
        };
        // transform =0D=0A to CRLF
        let mut string = str_replace(
            &string,
            &[
                (b"\t=0D=0A", b"=09\r\n"),
                (b" =0D=0A", b"=20\r\n"),
                (b"=0D=0A", b"\r\n"),
            ],
        );
        replace_last_blank(&mut string);
        string
    }
}

impl EncoderInterface for QpContentEncoder {
    fn encode_string(
        &self,
        string: &[u8],
        _charset: Option<&str>,
        _first_line_offset: i64,
        _max_line_length: i64,
    ) -> Result<Vec<u8>> {
        Ok(Self::standardize(&quoted_printable_encode(string)))
    }
}

impl ContentEncoderInterface for QpContentEncoder {
    fn encode_byte_stream(
        &self,
        stream: &mut dyn Read,
        max_line_length: i64,
    ) -> Result<Vec<Vec<u8>>> {
        let content = read_all(stream)?;
        Ok(vec![self.encode_string(
            &content,
            Some("utf-8"),
            0,
            max_line_length,
        )?])
    }

    fn get_name(&self) -> &'static str {
        "quoted-printable"
    }
}
