//! Port of Symfony\Component\Translation\Loader\MoFileLoader.php: gettext
//! `.mo` files, either byte order. Plural ids and forms are joined with
//! `|`; empty translations are dropped (`array_filter($messages, 'strlen')`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/MoFileLoader.php

use std::path::Path;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::double_pipes;
use super::file_loader::{FileLoader, contents, file_loader_interface};
use crate::exception::{Class, Error};

/// `MoFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MoFileLoader;

impl MoFileLoader {
    /// `MO_LITTLE_ENDIAN_MAGIC`.
    pub const MO_LITTLE_ENDIAN_MAGIC: u32 = 0x9504_12de;
    /// `MO_BIG_ENDIAN_MAGIC`.
    pub const MO_BIG_ENDIAN_MAGIC: u32 = 0xde12_0495;
    /// `MO_HEADER_SIZE`.
    pub const MO_HEADER_SIZE: usize = 28;
}

fn invalid() -> Error {
    Error::new(
        Class::InvalidResource,
        "MO stream content has an invalid format.",
    )
}

/// A stream over the file's bytes: `fread()` past the end gives fewer
/// bytes, as PHP's does.
struct Stream<'a> {
    data: &'a [u8],
    position: usize,
}

impl Stream<'_> {
    fn read(&mut self, length: usize) -> &[u8] {
        let start = self.position.min(self.data.len());
        let end = start.saturating_add(length).min(self.data.len());
        self.position = end;
        &self.data[start..end]
    }

    /// `readLong()`: `unpack('V1'|'N1', fread(4))`; a short read is
    /// `unpack()`'s `false`, whose `current()` is `false`, `0` as an int.
    fn read_long(&mut self, big_endian: bool) -> usize {
        let bytes = self.read(4);
        let Ok(bytes) = <[u8; 4]>::try_from(bytes) else {
            return 0;
        };
        let value = if big_endian {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        };
        value as usize
    }

    fn seek(&mut self, offset: usize) {
        self.position = offset;
    }
}

impl FileLoader for MoFileLoader {
    fn load_resource(&self, _resource: &[u8], path: &Path) -> Result<Value, Error> {
        let data = contents(path);
        if data.len() < Self::MO_HEADER_SIZE {
            return Err(invalid());
        }
        let mut stream = Stream {
            data: &data,
            position: 0,
        };
        let magic = stream.read_long(false);
        let big_endian = if magic == Self::MO_LITTLE_ENDIAN_MAGIC as usize {
            false
        } else if magic == Self::MO_BIG_ENDIAN_MAGIC as usize {
            true
        } else {
            return Err(invalid());
        };

        // formatRevision
        stream.read_long(big_endian);
        let count = stream.read_long(big_endian);
        let offset_id = stream.read_long(big_endian);
        let offset_translated = stream.read_long(big_endian);
        // sizeHashes, offsetHashes
        stream.read_long(big_endian);
        stream.read_long(big_endian);

        let mut messages = PhpArray::new();
        for i in 0..count {
            stream.seek(offset_id + i * 8);
            let length = stream.read_long(big_endian);
            let offset = stream.read_long(big_endian);
            if length < 1 {
                continue;
            }
            stream.seek(offset);
            let mut singular = stream.read(length).to_vec();
            let mut plural = None;
            if let Some(nul) = singular.iter().position(|&b| b == 0) {
                // `[$singularId, $pluralId] = explode("\000", ...)`
                let rest = &singular[nul + 1..];
                let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
                plural = Some(rest[..end].to_vec());
                singular.truncate(nul);
            }

            stream.seek(offset_translated + i * 8);
            let length = stream.read_long(big_endian);
            let offset = stream.read_long(big_endian);
            if length < 1 {
                continue;
            }
            stream.seek(offset);
            // `implode('|', (array) $translated)` of the NUL-separated forms
            let is_plural = plural.is_some();
            let translated: Vec<Vec<u8>> = stream
                .read(length)
                .split(|&b| b == 0)
                .map(|form| {
                    if is_plural {
                        double_pipes(form)
                    } else {
                        form.to_vec()
                    }
                })
                .collect();
            let translated = translated.join(&b'|');

            // `array_filter($messages, 'strlen')` leaves no empty ones
            if !singular.is_empty() {
                let mut id = singular;
                if let Some(plural) = plural {
                    id = double_pipes(&id);
                    id.push(b'|');
                    id.extend_from_slice(&double_pipes(&plural));
                }
                messages.insert(Key::from_bytes(&id), Value::string(translated));
            }
        }

        Ok(Value::Array(messages))
    }
}

file_loader_interface!(MoFileLoader);
