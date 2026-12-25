//! Port of Symfony\Component\Mime\CharacterStream (internal): a byte
//! string read as characters of a charset, UTF-8 or a fixed width. An
//! invalid UTF-8 sequence reads as `?`.
//!
//! A PHP stream resource as input is a [`std::io::Read`]
//! ([`CharacterStream::from_reader`]), read in 16,372-byte blocks as
//! upstream does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime CharacterStream.php

use std::collections::BTreeSet;
use std::io::Read;

/// `UTF8_LENGTH_MAP`: the length of the UTF-8 sequence a byte starts, 0
/// for a byte that cannot start one.
const fn utf8_length(byte: u8) -> usize {
    match byte {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf7 => 4,
        0xf8..=0xfb => 5,
        0xfc..=0xfd => 6,
        // 0x80..=0xbf, 0xfe, 0xff
        _ => 0,
    }
}

/// `CharacterStream`.
#[derive(Debug, Clone, Default)]
pub struct CharacterStream {
    data: Vec<u8>,
    data_size: usize,
    /// `$map['p']`: the end offset of each character (of an invalid one,
    /// the offset of the next character).
    positions: Vec<usize>,
    /// `$map['i']`: the invalid characters.
    invalid: BTreeSet<usize>,
    char_count: usize,
    current_pos: usize,
    fixed_width: usize,
}

impl CharacterStream {
    /// `new CharacterStream($input, $charset)` of a string; `None` is
    /// PHP's `null` charset, UTF-8.
    pub fn new(input: &[u8], charset: Option<&str>) -> Self {
        let mut stream = Self::with_charset(charset);
        stream.write(input);
        stream
    }

    /// `new CharacterStream($resource, $charset)`.
    pub fn from_reader(input: &mut dyn Read, charset: Option<&str>) -> std::io::Result<Self> {
        let mut stream = Self::with_charset(charset);
        let mut block = vec![0; 16372];
        loop {
            let read = input.read(&mut block)?;
            if read == 0 {
                break;
            }
            stream.write(&block[..read]);
        }
        Ok(stream)
    }

    fn with_charset(charset: Option<&str>) -> Self {
        let charset = charset.unwrap_or("").trim().to_lowercase();
        let charset = if charset.is_empty() {
            "utf-8"
        } else {
            charset.as_str()
        };
        let fixed_width = match charset {
            "utf-8" | "utf8" => 0,
            // 16 bits
            "ucs2" | "ucs-2" | "utf16" | "utf-16" => 2,
            // 32 bits
            "ucs4" | "ucs-4" | "utf32" | "utf-32" => 4,
            // 7-8 bit charsets and the fallback
            _ => 1,
        };
        Self {
            fixed_width,
            ..Self::default()
        }
    }

    /// `read($length)`: up to `length` characters, `None` at the end.
    pub fn read(&mut self, length: usize) -> Option<Vec<u8>> {
        if self.current_pos >= self.char_count {
            return None;
        }
        let length = length.min(self.char_count - self.current_pos);
        if self.fixed_width > 0 {
            let start = (self.current_pos * self.fixed_width).min(self.data.len());
            let end = (start + length * self.fixed_width).min(self.data.len());
            self.current_pos += length;
            return Some(self.data[start..end].to_vec());
        }
        let end = (self.current_pos + length).min(self.char_count);
        let mut ret = Vec::new();
        let mut start = if self.current_pos > 0 {
            self.positions[self.current_pos - 1]
        } else {
            0
        };
        let mut to = start;
        while self.current_pos < end {
            if self.invalid.contains(&self.current_pos) {
                ret.extend_from_slice(self.slice(start, to));
                ret.push(b'?');
                start = self.positions[self.current_pos];
                to = start;
            } else {
                to = self.positions[self.current_pos];
            }
            self.current_pos += 1;
        }
        ret.extend_from_slice(self.slice(start, to));
        Some(ret)
    }

    /// `substr($this->data, $start, $to - $start)`: empty when `to` is not
    /// past `start`.
    fn slice(&self, start: usize, to: usize) -> &[u8] {
        let start = start.min(self.data.len());
        let to = to.clamp(start, self.data.len());
        &self.data[start..to]
    }

    /// `readBytes($length)`: the bytes of up to `length` characters.
    pub fn read_bytes(&mut self, length: usize) -> Option<Vec<u8>> {
        self.read(length)
    }

    /// `setPointer($charOffset)`.
    pub fn set_pointer(&mut self, char_offset: usize) {
        self.current_pos = char_offset.min(self.char_count);
    }

    /// `write($chars)`.
    pub fn write(&mut self, chars: &[u8]) {
        self.data.extend_from_slice(chars);
        let ignored = if self.fixed_width > 0 {
            let ignored = chars.len() % self.fixed_width;
            self.char_count += (chars.len() - ignored) / self.fixed_width;
            ignored
        } else {
            let (found, ignored) = self.utf8_char_positions(chars, self.data_size);
            self.char_count += found;
            ignored
        };
        self.data_size = self.data.len() - ignored;
    }

    /// `getUtf8CharPositions()`: the characters found, and the number of
    /// bytes of an incomplete character at the end.
    fn utf8_char_positions(&mut self, string: &[u8], start_offset: usize) -> (usize, usize) {
        let strlen = string.len();
        let mut found = 0;
        let mut invalid = false;
        let mut ignored = 0;
        let mut i = 0;
        'chars: while i < strlen {
            let size = utf8_length(string[i]);
            if size == 0 {
                // char is invalid, we must wait for a resync
                invalid = true;
                i += 1;
                continue;
            }
            if invalid {
                // the chars are marked as invalid and a new char starts
                self.invalid.insert(self.positions.len());
                self.positions.push(start_offset + i);
                found += 1;
                invalid = false;
            }
            if i + size > strlen {
                ignored = strlen - i;
                break;
            }
            let mut j = 1;
            while j < size {
                let byte = string[i + j];
                if !(0x80..0xc0).contains(&byte) {
                    // char is invalid, we must wait for a resync
                    invalid = true;
                    i += 1;
                    continue 'chars;
                }
                j += 1;
            }
            // a complete char
            self.positions.push(start_offset + i + size);
            i += j;
            found += 1;
        }
        (found, ignored)
    }
}
