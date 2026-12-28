//! Port of Symfony\Component\Translation\Dumper\IniFileDumper.php: one `source="target"` line per
//! message, the `\`, `"` and `${` of the target escaped.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/IniFileDumper.php

use php2rs_compatibility_tools::value::PhpArray;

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
            escape_target(target.as_bytes(), &mut output);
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

/// The target as the text of a double-quoted string.
fn escape_target(target: &[u8], output: &mut Vec<u8>) {
    for (i, &byte) in target.iter().enumerate() {
        let next = target.get(i + 1);
        match byte {
            b'\\' => output.extend_from_slice(br"\\"),
            b'$' if next == Some(&b'{') => output.extend_from_slice(br"\$"),
            // PHP treats \" at the end of a line as a closing quote, so put
            // the line break in a new quoted string.
            b'"' if matches!(next, Some(b'\n' | b'\r')) => output.extend_from_slice(br#"\""""#),
            b'"' => output.extend_from_slice(br#"\""#),
            _ => output.push(byte),
        }
    }
}
