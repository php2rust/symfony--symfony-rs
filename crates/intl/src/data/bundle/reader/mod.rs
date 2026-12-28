//! The bundle readers: `BundleReaderInterface` and its implementations,
//! and `BundleEntryReader`.
//!
//! Upstream: symfony/intl Data/Bundle/Reader/BundleReaderInterface.php

mod buffered_bundle_reader;
mod bundle_entry_reader;
mod json_bundle_reader;
mod php_bundle_reader;

pub use buffered_bundle_reader::BufferedBundleReader;
pub use bundle_entry_reader::BundleEntryReader;
pub(crate) use bundle_entry_reader::array_merge;
pub use json_bundle_reader::JsonBundleReader;
pub use php_bundle_reader::PhpBundleReader;
use php2rs_compatibility_tools::value::Value;

use crate::Error;

/// `BundleReaderInterface`: reads a resource bundle.
pub trait BundleReader {
    /// `read($path, $locale)`: the bundle of a locale in a directory.
    ///
    /// # Errors
    ///
    /// `ResourceBundleNotFoundException`, `RuntimeException`.
    fn read(&mut self, path: &str, locale: &str) -> Result<Value, Error>;
}
