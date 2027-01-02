//! Port of Symfony\Component\Translation\Dumper\MoFileDumper.php: a
//! little-endian gettext MO file without a hash table.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/MoFileDumper.php

use php2rs_compatibility_tools::value::PhpArray;

use super::file_dumper::{DEFAULT_RELATIVE_PATH_TEMPLATE, FileDumper};
use super::{relative_path_template, sorted_by_id};
use crate::exception::Error;
use crate::loader::MoFileLoader;
use crate::message_catalogue::MessageCatalogue;

/// `writeLong($str)`: `pack('V*', $str)`.
fn write_long(out: &mut Vec<u8>, value: usize) {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "pack('V') keeps the low 32 bits"
    )]
    out.extend_from_slice(&(value as u32).to_le_bytes());
}

/// `MoFileDumper`.
#[derive(Debug, Clone)]
pub struct MoFileDumper {
    relative_path_template: String,
}

impl Default for MoFileDumper {
    fn default() -> Self {
        Self {
            relative_path_template: DEFAULT_RELATIVE_PATH_TEMPLATE.to_owned(),
        }
    }
}

relative_path_template!(MoFileDumper);

impl MoFileDumper {
    /// `new MoFileDumper()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl FileDumper for MoFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        _options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let mut sources = Vec::new();
        let mut targets = Vec::new();
        let mut offsets = Vec::new();
        let mut size = 0;
        // gettext looks messages up with a binary search
        for (source, target) in sorted_by_id(messages, domain) {
            let target = target.to_php_string().unwrap_or_default();
            offsets.push([
                sources.len(),
                source.len(),
                targets.len(),
                target.as_bytes().len(),
            ]);
            sources.extend_from_slice(&source);
            sources.push(0);
            targets.extend_from_slice(target.as_bytes());
            targets.push(0);
            size += 1;
        }

        let header_size = MoFileLoader::MO_HEADER_SIZE;
        let header = [
            MoFileLoader::MO_LITTLE_ENDIAN_MAGIC as usize,
            0,
            size,
            header_size,
            header_size + (8 * size),
            0,
            header_size + (16 * size),
        ];

        let sources_size = sources.len();
        let sources_start = header[6];
        let mut source_offsets = Vec::new();
        let mut target_offsets = Vec::new();
        for offset in offsets {
            write_long(&mut source_offsets, offset[1]);
            write_long(&mut source_offsets, offset[0] + sources_start);
            write_long(&mut target_offsets, offset[3]);
            write_long(
                &mut target_offsets,
                offset[2] + sources_start + sources_size,
            );
        }

        let mut output = Vec::new();
        for value in header {
            write_long(&mut output, value);
        }
        output.extend_from_slice(&source_offsets);
        output.extend_from_slice(&target_offsets);
        output.extend_from_slice(&sources);
        output.extend_from_slice(&targets);
        Ok(output)
    }

    fn get_extension(&self) -> &'static str {
        "mo"
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
