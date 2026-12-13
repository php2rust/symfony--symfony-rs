//! Port of Symfony\Component\Translation\Dumper\IniFileDumper.php: one `source="target"` line per
//! message, the `"` of the target escaped.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/IniFileDumper.php

use php_value::PhpArray;

use super::file_dumper::{DEFAULT_RELATIVE_PATH_TEMPLATE, FileDumper};
use super::relative_path_template;
use crate::exception::Error;
use crate::message_catalogue::MessageCatalogue;

/// `IniFileDumper`.
#[derive(Debug, Clone)]
pub struct IniFileDumper {
    relative_path_template: String,
}

impl Default for IniFileDumper {
    fn default() -> Self {
        Self {
            relative_path_template: DEFAULT_RELATIVE_PATH_TEMPLATE.to_owned(),
        }
    }
}

relative_path_template!(IniFileDumper);

impl IniFileDumper {
    /// `new IniFileDumper()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl FileDumper for IniFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let _ = options;
        let mut output = Vec::new();
        for (source, target) in messages.all(Some(domain)).iter() {
            let target = target.to_php_string().unwrap_or_default();
            output.extend_from_slice(&source.bytes());
            output.extend_from_slice(b"=\"");
            for &byte in target.as_bytes() {
                if byte == b'"' {
                    output.push(b'\\');
                }
                output.push(byte);
            }
            output.extend_from_slice(b"\"\n");
        }
        Ok(output)
    }

    fn get_extension(&self) -> &'static str {
        "ini"
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
