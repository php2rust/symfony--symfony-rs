//! `PhpBundleReader`: a bundle from `<path>/<locale>.php`, the reader
//! symfony/intl's own classes use.
//!
//! The data files of this port are symfony/intl's PHP bundles converted to
//! JSON (`Resources/data`), so `include $fileName` reads `<locale>.json`
//! next to where `<locale>.php` was; the messages name the `.php` file, as
//! PHP's do. There are no `.php.gz` bundles in the data.
//!
//! Upstream: symfony/intl Data/Bundle/Reader/PhpBundleReader.php

use php2rs_compatibility_tools::value::Value;

use super::BundleReader;
use super::json_bundle_reader::{JsonBundleReader, dirname};
use crate::Error;

/// `PhpBundleReader`.
#[derive(Debug, Default, Clone, Copy)]
pub struct PhpBundleReader;

impl BundleReader for PhpBundleReader {
    fn read(&mut self, path: &str, locale: &str) -> Result<Value, Error> {
        let file_name = format!("{path}/{locale}.php");
        let not_found = || {
            Error::ResourceBundleNotFound(format!(
                "The resource bundle \"{file_name}\" does not exist."
            ))
        };
        // prevent directory traversal attacks
        if dirname(&file_name) != path {
            return Err(not_found());
        }
        // `include $fileName`: the bundle as converted to JSON.
        JsonBundleReader.read(path, locale).map_err(|e| match e {
            Error::ResourceBundleNotFound(_) => not_found(),
            e => e,
        })
    }
}
