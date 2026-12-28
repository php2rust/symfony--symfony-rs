//! Port of Symfony\Component\Translation\Dumper\CsvFileDumper.php: one
//! `fputcsv()` line (source, target) per message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/CsvFileDumper.php

use php2rs_compatibility_tools::value::PhpArray;

use super::file_dumper::{DEFAULT_RELATIVE_PATH_TEMPLATE, FileDumper};
use super::relative_path_template;
use crate::exception::Error;
use crate::message_catalogue::MessageCatalogue;
use crate::php::csv::fputcsv;

/// `CsvFileDumper`.
#[derive(Debug, Clone)]
pub struct CsvFileDumper {
    relative_path_template: String,
    delimiter: u8,
    enclosure: u8,
}

impl Default for CsvFileDumper {
    fn default() -> Self {
        Self {
            relative_path_template: DEFAULT_RELATIVE_PATH_TEMPLATE.to_owned(),
            delimiter: b';',
            enclosure: b'"',
        }
    }
}

relative_path_template!(CsvFileDumper);

impl CsvFileDumper {
    /// `new CsvFileDumper()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `setCsvControl($delimiter, $enclosure)`: their first bytes.
    pub fn set_csv_control(&mut self, delimiter: &[u8], enclosure: &[u8]) {
        self.delimiter = delimiter.first().copied().unwrap_or(b';');
        self.enclosure = enclosure.first().copied().unwrap_or(b'"');
    }
}

impl FileDumper for CsvFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        _options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let mut output = Vec::new();
        for (source, target) in messages.all(Some(domain)).iter() {
            let target = target.to_php_string().unwrap_or_default();
            output.extend_from_slice(&fputcsv(
                &[source.bytes().into_owned(), target.as_bytes().to_vec()],
                self.delimiter,
                self.enclosure,
                b"\n",
            ));
        }
        Ok(output)
    }

    fn get_extension(&self) -> &'static str {
        "csv"
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
