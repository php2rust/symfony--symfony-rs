//! The tests of Tests/Dumper, and what they share.
//!
//! Upstream: none

mod csv_file_dumper_test;
mod file_dumper_test;
mod icu_res_file_dumper_test;
mod ini_file_dumper_test;
mod json_file_dumper_test;
mod mo_file_dumper_test;
mod php_file_dumper_test;
mod po_file_dumper_test;
mod qt_file_dumper_test;
mod xliff_file_dumper_test;
mod yaml_file_dumper_test;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_translation::MessageCatalogue;
use php2rs_rustfony_translation::dumper::FileDumper;

use crate::common::{fixture, messages};

/// `new MessageCatalogue($locale)` with `add($messages)`.
pub fn catalogue_with(locale: &str, pairs: &[(&str, &str)]) -> MessageCatalogue {
    let catalogue = MessageCatalogue::new(locale, PhpArray::new());
    catalogue.add(&messages(pairs), b"messages");
    catalogue
}

/// `assertStringEqualsFile(__DIR__.'/../Fixtures/'.$name, $actual)`.
pub fn assert_equals_fixture(name: &str, actual: &[u8]) {
    let path = String::from_utf8(fixture(name)).unwrap();
    let expected = std::fs::read(&path).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&expected),
        String::from_utf8_lossy(actual)
    );
    assert_eq!(expected, actual);
}

/// `formatCatalogue($catalogue, $domain, $options)`.
pub fn format(
    dumper: &dyn FileDumper,
    catalogue: &MessageCatalogue,
    domain: &str,
    options: &PhpArray,
) -> Vec<u8> {
    dumper
        .format_catalogue(catalogue, domain.as_bytes(), options)
        .unwrap()
}
