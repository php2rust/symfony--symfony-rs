//! Port of Symfony\Component\Translation\Loader\CsvFileLoader.php: one
//! `id;translation` record per line (`fgetcsv()` with an empty escape
//! character); records that are not two fields, or whose id starts with
//! `#`, are skipped.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/CsvFileLoader.php

use std::path::Path;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::file_loader::{FileLoader, file_loader_interface};
use super::local::{quoted, read};
use crate::exception::{Class, Error};
use crate::php::csv::CsvReader;

/// `CsvFileLoader`.
#[derive(Clone, Copy, Debug)]
pub struct CsvFileLoader {
    delimiter: u8,
    enclosure: u8,
}

impl Default for CsvFileLoader {
    fn default() -> Self {
        Self {
            delimiter: b';',
            enclosure: b'"',
        }
    }
}

impl CsvFileLoader {
    pub fn new() -> Self {
        Self::default()
    }

    /// `setCsvControl($delimiter, $enclosure)`.
    pub const fn set_csv_control(&mut self, delimiter: u8, enclosure: u8) {
        self.delimiter = delimiter;
        self.enclosure = enclosure;
    }
}

impl FileLoader for CsvFileLoader {
    fn load_resource(&self, resource: &[u8], path: &Path) -> Result<Value, Error> {
        let data = read(path).ok_or_else(|| {
            Error::new(
                Class::NotFoundResource,
                quoted("Error opening file \"", resource, "\"."),
            )
        })?;
        let mut messages = PhpArray::new();
        let mut reader = CsvReader::new(data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&data));
        while let Some(record) = reader.fgetcsv(self.delimiter, self.enclosure) {
            // empty lines are read as [null]
            if let [Some(id), Some(translation)] = record.as_slice()
                && !id.starts_with(b"#")
            {
                messages.insert(Key::from_bytes(id), Value::string(translation.as_slice()));
            }
        }
        Ok(Value::Array(messages))
    }
}

file_loader_interface!(CsvFileLoader);
