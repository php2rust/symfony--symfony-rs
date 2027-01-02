//! Port of Symfony\Component\Translation\Dumper\IcuResFileDumper.php: an
//! ICU resource bundle (`.res`) of one table of strings, at
//! `%domain%/%locale%.res`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/IcuResFileDumper.php

use php2rs_compatibility_tools::value::PhpArray;

use super::file_dumper::FileDumper;
use super::{relative_path_template, sorted_by_id};
use crate::exception::Error;
use crate::message_catalogue::MessageCatalogue;

/// `writePadding($data)`.
fn write_padding(data: &[u8]) -> Vec<u8> {
    let padding = data.len() % 4;
    if padding == 0 {
        Vec::new()
    } else {
        vec![0xaa; 4 - padding]
    }
}

/// `getPosition($data)`, as `pack()` takes it (a whole number).
fn get_position(data: &[u8]) -> usize {
    (data.len() + 28) / 4
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "pack('v') and pack('V') keep the low 16 and 32 bits"
)]
fn pack_v16(value: usize) -> [u8; 2] {
    (value as u16).to_le_bytes()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "pack('V') keeps the low 32 bits"
)]
fn pack_v32(value: usize) -> [u8; 4] {
    (value as u32).to_le_bytes()
}

/// `IcuResFileDumper`.
#[derive(Debug, Clone)]
pub struct IcuResFileDumper {
    relative_path_template: String,
}

impl Default for IcuResFileDumper {
    fn default() -> Self {
        Self {
            relative_path_template: "%domain%/%locale%.%extension%".to_owned(),
        }
    }
}

relative_path_template!(IcuResFileDumper);

impl IcuResFileDumper {
    /// `new IcuResFileDumper()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl FileDumper for IcuResFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        _options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let translations = sorted_by_id(messages, domain);
        let mut data = Vec::new();
        let mut key_positions = Vec::new();
        let mut resources = Vec::new();

        for (source, _) in &translations {
            key_positions.push(data.len() + 28);
            data.extend_from_slice(source);
            data.push(0);
        }

        let padding = write_padding(&data);
        data.extend_from_slice(&padding);
        let key_top = get_position(&data);

        for (_, target) in &translations {
            resources.extend_from_slice(&pack_v32(get_position(&data)));
            let target = target.to_php_string().unwrap_or_default();
            // mb_convert_encoding($target, 'UTF-16LE', 'UTF-8')
            let units: Vec<u16> = String::from_utf8_lossy(target.as_bytes())
                .encode_utf16()
                .collect();
            data.extend_from_slice(&pack_v32(units.len()));
            data.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
            data.extend_from_slice(&[0, 0]);
            let padding = write_padding(&data);
            data.extend_from_slice(&padding);
        }

        let res_offset = get_position(&data);
        // A table stores the positions of its keys on 16 bits, and a "table32" on 32 bits
        let is_long = key_positions.last().is_some_and(|last| *last > 0xffff);
        for value in std::iter::once(translations.len()).chain(key_positions) {
            if is_long {
                data.extend_from_slice(&pack_v32(value));
            } else {
                data.extend_from_slice(&pack_v16(value));
            }
        }
        let padding = write_padding(&data);
        data.extend_from_slice(&padding);
        data.extend_from_slice(&resources);

        let bundle_top = get_position(&data);

        let mut root = Vec::new();
        for value in [
            res_offset + (if is_long { 4 } else { 2 } << 28), // Resource Offset + Resource Type
            6,                                                // Index length
            key_top,                                          // Index keys top
            bundle_top,                                       // Index resources top
            bundle_top,                                       // Index bundle top
            translations.len(),                               // Index max table length
            0,                                                // Index attributes
        ] {
            root.extend_from_slice(&pack_v32(value));
        }

        let mut header = pack_v16(32).to_vec(); // Header size
        header.extend_from_slice(&[0xda, 0x27]); // Magic number 1 and 2
        for value in [20, 0, 0, 2] {
            // Rest of the header, ..., Size of a char
            header.extend_from_slice(&pack_v16(value));
        }
        header.extend_from_slice(&[
            0x52, 0x65, 0x73, 0x42, // Data format identifier
            1, 2, 0, 0, // Data version
            1, 4, 0, 0, // Unicode version
        ]);
        header.resize(32, 0);

        let mut output = header;
        output.extend_from_slice(&root);
        output.extend_from_slice(&data);
        Ok(output)
    }

    fn get_extension(&self) -> &'static str {
        "res"
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
