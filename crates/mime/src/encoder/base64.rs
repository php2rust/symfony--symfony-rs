//! Port of Symfony\Component\Mime\Encoder\Base64Encoder,
//! `Base64ContentEncoder` and `Base64MimeHeaderEncoder`.
//!
//! `Base64ContentEncoder::encodeByteStream()` reads the stream to its end,
//! then gives the chunks of whole lines that upstream's generator gives
//! while it reads. `Base64MimeHeaderEncoder` with the `iso-2022-jp`
//! charset calls `mb_encode_mimeheader()`, which is not ported
//! (`Class::NotPorted`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Encoder/Base64Encoder.php Encoder/Base64ContentEncoder.php Encoder/Base64MimeHeaderEncoder.php

use std::io::Read;

use php2rs_compatibility_tools::value::base64;

use super::{
    ContentEncoderInterface, EncoderInterface, MimeHeaderEncoderInterface, READ_LENGTH, read_all,
};
use crate::exception::{Class, Error, Result};

/// `Base64Encoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Base64Encoder;

/// `0 >= $maxLineLength || 76 < $maxLineLength ? 76 : $maxLineLength`.
fn line_length(max_line_length: i64) -> usize {
    usize::try_from(max_line_length)
        .ok()
        .filter(|&length| (1..=76).contains(&length))
        .unwrap_or(76)
}

/// `chunk_split($string, $length, "\r\n")`: a break after every chunk,
/// the last one included.
fn chunk_split(string: &[u8], length: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(string.len() + string.len() / length * 2 + 2);
    for chunk in string.chunks(length) {
        out.extend_from_slice(chunk);
        out.extend_from_slice(b"\r\n");
    }
    out
}

/// PHP's `trim()`: " \t\n\r\0\x0B" off both ends.
fn trim(bytes: &[u8]) -> &[u8] {
    let blank = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = bytes.iter().position(|b| !blank(b)).unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !blank(b))
        .map_or(start, |i| i + 1);
    &bytes[start..end]
}

/// `substr($string, $offset)` and `substr($string, 0, $length)` for a
/// length that may be negative (PHP counts it from the end).
fn split_at_php(string: &[u8], length: i64) -> (&[u8], &[u8]) {
    let len = i64::try_from(string.len()).unwrap_or(i64::MAX);
    let at = if length < 0 {
        (len + length).max(0)
    } else {
        length.min(len)
    };
    let at = usize::try_from(at).unwrap_or(0);
    string.split_at(at)
}

impl Base64Encoder {
    /// `Base64Encoder::encodeString()`.
    fn encode(string: &[u8], first_line_offset: i64, max_line_length: i64) -> Vec<u8> {
        let max_line_length = line_length(max_line_length);
        let encoded = base64::encode(string).into_bytes();
        let mut first_line = Vec::new();
        let rest: &[u8] = if first_line_offset == 0 {
            &encoded
        } else {
            let length = i64::try_from(max_line_length).unwrap_or(76) - first_line_offset;
            let (first, tail) = split_at_php(&encoded, length);
            first_line.extend_from_slice(first);
            first_line.extend_from_slice(b"\r\n");
            tail
        };
        first_line.extend_from_slice(trim(&chunk_split(rest, max_line_length)));
        first_line
    }
}

impl EncoderInterface for Base64Encoder {
    fn encode_string(
        &self,
        string: &[u8],
        _charset: Option<&str>,
        first_line_offset: i64,
        max_line_length: i64,
    ) -> Result<Vec<u8>> {
        Ok(Self::encode(string, first_line_offset, max_line_length))
    }
}

/// `Base64ContentEncoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Base64ContentEncoder;

impl EncoderInterface for Base64ContentEncoder {
    fn encode_string(
        &self,
        string: &[u8],
        _charset: Option<&str>,
        first_line_offset: i64,
        max_line_length: i64,
    ) -> Result<Vec<u8>> {
        Ok(Base64Encoder::encode(
            string,
            first_line_offset,
            max_line_length,
        ))
    }
}

impl ContentEncoderInterface for Base64ContentEncoder {
    fn encode_byte_stream(
        &self,
        stream: &mut dyn Read,
        max_line_length: i64,
    ) -> Result<Vec<Vec<u8>>> {
        let max_line_length = line_length(max_line_length);
        // whole lines only, so that a chunk has no padding but the last one
        let whole_lines = 3 * max_line_length;
        let line_length = i64::try_from(max_line_length).unwrap_or(76);
        let content = read_all(stream)?;
        let mut chunks: Vec<Vec<u8>> = Vec::new();
        let mut push = |data: &[u8]| {
            let mut chunk = if chunks.is_empty() {
                Vec::new()
            } else {
                b"\r\n".to_vec()
            };
            chunk.extend_from_slice(&Base64Encoder::encode(data, 0, line_length));
            chunks.push(chunk);
        };
        let (mut start, mut read) = (0, 0);
        while read < content.len() {
            read = (read + READ_LENGTH).min(content.len());
            let length = (read - start) / whole_lines * whole_lines;
            if length > 0 {
                push(&content[start..start + length]);
                start += length;
            }
        }
        if start < content.len() {
            push(&content[start..]);
        }
        Ok(chunks)
    }

    fn get_name(&self) -> &'static str {
        "base64"
    }
}

/// `Base64MimeHeaderEncoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Base64MimeHeaderEncoder;

impl EncoderInterface for Base64MimeHeaderEncoder {
    fn encode_string(
        &self,
        string: &[u8],
        charset: Option<&str>,
        first_line_offset: i64,
        max_line_length: i64,
    ) -> Result<Vec<u8>> {
        if charset.unwrap_or("").eq_ignore_ascii_case("iso-2022-jp") {
            return Err(Error::new(
                Class::NotPorted,
                "mb_encode_mimeheader() (the iso-2022-jp charset) is not ported",
            ));
        }
        Ok(Base64Encoder::encode(
            string,
            first_line_offset,
            max_line_length,
        ))
    }
}

impl MimeHeaderEncoderInterface for Base64MimeHeaderEncoder {
    fn get_name(&self) -> &'static str {
        "B"
    }
}
