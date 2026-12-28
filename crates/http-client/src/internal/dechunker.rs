//! Port of Symfony\Component\HttpClient\Internal\Dechunker.php: a decoder
//! for the chunked transfer coding that takes its input in pieces.
//!
//! Upstream: symfony/http-client Internal/Dechunker.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::exception::{Exception, Result};
use crate::response::transport::{push_header, trim};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Size,
    SizeExt,
    SizeLf,
    Data,
    DataCr,
    DataLf,
    Trailer,
    Done,
}

/// `Dechunker`.
#[derive(Debug, Clone, Default)]
pub struct Dechunker {
    state: State,
    size: Vec<u8>,
    remaining: usize,
    trailer_line: Vec<u8>,
    trailer_size: usize,
    trailers: PhpArray,
}

/// `2 * PHP_INT_SIZE - 1`: the most hex digits a chunk size may have.
const MAX_SIZE_DIGITS: usize = 2 * 8 - 1;
/// `MAX_TRAILER_SIZE`.
const MAX_TRAILER_SIZE: usize = 16384;

impl Dechunker {
    pub fn new() -> Self {
        Self::default()
    }

    /// `isFinished()`: the terminal chunk was read, and the trailer section
    /// when it started.
    pub fn is_finished(&self) -> bool {
        self.state == State::Done || (self.state == State::Trailer && 0 == self.trailer_size)
    }

    /// `getTrailers()`: the trailer fields, with lowercase names as keys.
    pub const fn get_trailers(&self) -> &PhpArray {
        &self.trailers
    }

    /// `dechunk($data)`: the body bytes in `data`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the chunked encoding is malformed.
    #[expect(clippy::too_many_lines, reason = "upstream's method")]
    pub fn dechunk(&mut self, data: &[u8]) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut offset = 0;
        let len = data.len();

        while offset < len {
            if self.state == State::Size {
                let spn = data[offset..]
                    .iter()
                    .take_while(|b| b.is_ascii_hexdigit())
                    .count();
                if 0 < spn {
                    self.size.extend_from_slice(&data[offset..offset + spn]);
                    let zeros = self.size.iter().take_while(|&&b| b == b'0').count();
                    self.size.drain(..zeros);
                    if self.size.is_empty() {
                        self.size.push(b'0');
                    }
                    offset += spn;

                    if MAX_SIZE_DIGITS < self.size.len() {
                        return Err(Exception::transport(
                            "Malformed chunked body: chunk size is too big.",
                        ));
                    }
                    continue;
                }

                if self.size.is_empty() {
                    return Err(Exception::transport(
                        "Malformed chunked body: invalid chunk size.",
                    ));
                }

                self.state = State::SizeExt;
            }

            match self.state {
                State::Size => {}
                State::SizeExt => {
                    offset += data[offset..]
                        .iter()
                        .take_while(|&&b| b != b'\r' && b != b'\n')
                        .count();
                    if len == offset {
                        continue;
                    }

                    if b'\r' == data[offset] {
                        offset += 1;
                    }

                    self.state = State::SizeLf;
                }
                State::SizeLf => {
                    if b'\n' != data[offset] {
                        return Err(Exception::transport(
                            "Malformed chunked body: invalid line ending after chunk size.",
                        ));
                    }

                    offset += 1;
                    self.remaining = self.size_value();
                    self.state = if self.remaining == 0 {
                        State::Trailer
                    } else {
                        State::Data
                    };
                    self.size.clear();
                }
                State::Data => {
                    let end = len.min(offset + self.remaining);
                    let chunk = &data[offset..end];
                    out.extend_from_slice(chunk);
                    offset += chunk.len();
                    self.remaining -= chunk.len();

                    if 0 == self.remaining {
                        self.state = State::DataCr;
                    }
                }
                State::DataCr => {
                    if b'\r' == data[offset] {
                        offset += 1;
                    }

                    self.state = State::DataLf;
                }
                State::DataLf => {
                    if b'\n' != data[offset] {
                        return Err(Exception::transport(
                            "Malformed chunked body: invalid line ending after chunk data.",
                        ));
                    }

                    offset += 1;
                    self.state = State::Size;
                }
                State::Trailer => {
                    let Some(lf) = data[offset..].iter().position(|&b| b'\n' == b) else {
                        self.read_trailer(&data[offset..])?;

                        return Ok(out);
                    };

                    self.read_trailer(&data[offset..offset + lf])?;
                    offset += lf + 1;
                    let mut line = std::mem::take(&mut self.trailer_line);
                    while line.ends_with(b"\r") {
                        line.pop();
                    }

                    if line.is_empty() {
                        self.state = State::Done;
                    } else {
                        add_trailer(&mut self.trailers, &line);
                    }
                }
                // Anything after the trailer section is ignored
                State::Done => return Ok(out),
            }
        }

        Ok(out)
    }

    /// `readTrailer($data)`.
    fn read_trailer(&mut self, data: &[u8]) -> Result<()> {
        self.trailer_size += data.len();
        if MAX_TRAILER_SIZE < self.trailer_size {
            return Err(Exception::transport(
                "Malformed chunked body: trailer section is too big.",
            ));
        }

        self.trailer_line.extend_from_slice(data);
        Ok(())
    }

    /// `(int) hexdec($this->size)`: at most 15 hex digits, so it fits in
    /// 64 bits.
    fn size_value(&self) -> usize {
        let size = self.size.iter().fold(0_u64, |n, &b| {
            (n << 4) | u64::from(char::from(b).to_digit(16).unwrap_or(0))
        });
        usize::try_from(size).unwrap_or(usize::MAX)
    }
}

/// `$trailers[strtolower(trim($name))][] = trim($value)`, for a line that
/// has a colon.
pub(crate) fn add_trailer(trailers: &mut PhpArray, line: &[u8]) {
    if let Some(colon) = line.iter().position(|&b| b':' == b) {
        push_header(
            trailers,
            Key::from_bytes(&trim(&line[..colon]).to_ascii_lowercase()),
            Value::String(trim(&line[colon + 1..]).into()),
        );
    }
}
