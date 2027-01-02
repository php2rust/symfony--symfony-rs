//! Symfony\Component\Translation\Dumper: a catalogue written as files of a
//! format, one file per domain.
//!
//! Upstream: symfony/translation Dumper/DumperInterface.php

pub mod csv_file_dumper;
pub mod file_dumper;
pub mod icu_res_file_dumper;
pub mod ini_file_dumper;
pub mod json_file_dumper;
pub mod mo_file_dumper;
pub mod php_file_dumper;
pub mod po_file_dumper;
pub mod qt_file_dumper;
pub mod xliff_file_dumper;
pub mod yaml_file_dumper;

pub use csv_file_dumper::CsvFileDumper;
pub use file_dumper::FileDumper;
pub use icu_res_file_dumper::IcuResFileDumper;
pub use ini_file_dumper::IniFileDumper;
pub use json_file_dumper::JsonFileDumper;
pub use mo_file_dumper::MoFileDumper;
pub use php_file_dumper::PhpFileDumper;
use php2rs_compatibility_tools::value::{PhpArray, Value};
pub use po_file_dumper::PoFileDumper;
pub use qt_file_dumper::QtFileDumper;
pub use xliff_file_dumper::XliffFileDumper;
pub use yaml_file_dumper::YamlFileDumper;

use crate::exception::Error;
use crate::message_catalogue::MessageCatalogue;

/// `DumperInterface`.
pub trait DumperInterface: Send + Sync {
    /// `dump($messages, $options)`.
    fn dump(&self, messages: &MessageCatalogue, options: &PhpArray) -> Result<(), Error>;
}

/// The `setRelativePathTemplate()` of a file dumper, which keeps its
/// template in a `relative_path_template` field.
macro_rules! relative_path_template {
    ($dumper:ty) => {
        impl $dumper {
            /// `setRelativePathTemplate($relativePathTemplate)`.
            pub fn set_relative_path_template(&mut self, relative_path_template: &str) {
                relative_path_template.clone_into(&mut self.relative_path_template);
            }
        }
    };
}
pub(crate) use relative_path_template;

/// `ksort($messages->all($domain), SORT_STRING)`: the messages by the bytes
/// of their ids.
fn sorted_by_id(messages: &MessageCatalogue, domain: &[u8]) -> Vec<(Vec<u8>, Value)> {
    let mut sorted: Vec<_> = messages
        .all(Some(domain))
        .iter()
        .map(|(id, message)| (id.bytes().into_owned(), message.clone()))
        .collect();
    sorted.sort_by(|(left, _), (right, _)| left.cmp(right));
    sorted
}
