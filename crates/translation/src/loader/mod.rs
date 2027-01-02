//! Symfony\Component\Translation\Loader: the array, file (CSV, INI, JSON,
//! MO, PHP, PO, Qt, XLIFF, YAML) loaders.
//!
//! Upstream: none

mod local;
mod resource_bundle;

pub mod array_loader;
pub mod csv_file_loader;
pub mod file_loader;
pub mod icu_res_file_loader;
pub mod ini_file_loader;
pub mod json_file_loader;
pub mod loader_object;
pub mod mo_file_loader;
pub mod php_file_loader;
pub mod po_file_loader;
pub mod qt_file_loader;
pub mod xliff_file_loader;
pub mod yaml_file_loader;

pub use array_loader::ArrayLoader;
pub use csv_file_loader::CsvFileLoader;
pub use file_loader::FileLoader;
pub use icu_res_file_loader::{IcuDatFileLoader, IcuResFileLoader};
pub use ini_file_loader::IniFileLoader;
pub use json_file_loader::JsonFileLoader;
pub use loader_object::LoaderObject;
pub use mo_file_loader::MoFileLoader;
pub use php_file_loader::PhpFileLoader;
pub use po_file_loader::PoFileLoader;
pub use qt_file_loader::QtFileLoader;
pub use xliff_file_loader::{LoaderInterface, XliffFileLoader};
pub use yaml_file_loader::YamlFileLoader;

/// `str_replace('|', '||', $text)`: a literal pipe in a plural form.
fn double_pipes(text: &[u8]) -> Vec<u8> {
    let mut doubled = Vec::with_capacity(text.len());
    for &byte in text {
        doubled.push(byte);
        if byte == b'|' {
            doubled.push(byte);
        }
    }
    doubled
}
