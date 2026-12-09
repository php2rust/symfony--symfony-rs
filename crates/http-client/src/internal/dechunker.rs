//! Port of Symfony\Component\HttpClient\Internal\Dechunker.php: a decoder
//! for the chunked transfer coding that takes its input in pieces.
//!
//! Upstream: symfony/http-client Internal/Dechunker.php

use crate::exception::{Exception, Result};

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
}

/// `Dechunker`.
#[derive(Debug, Clone, Default)]
pub struct Dechunker {
    state: State,
    size: Vec<u8>,
    remaining: usize,
}

/// `2 * PHP_INT_SIZE - 1`: the most hex digits a chunk size may have.
const MAX_SIZE_DIGITS: usize = 2 * 8 - 1;

impl Dechunker {
    pub fn new() -> Self {
        Self::default()
    }

    /// `isFinished()`: the terminal chunk was read.
    pub fn is_finished(&self) -> bool {
        self.state == State::Trailer
    }

    /// `dechunk($data)`: the body bytes in `data`.
    ///
    /// # Errors
    ///
    /// A `TransportException` when the chunked encoding is malformed.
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
                // Trailer fields and anything else after the terminal chunk are ignored
                State::Trailer => return Ok(out),
            }
        }

        Ok(out)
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
