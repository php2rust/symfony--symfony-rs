//! `class_exists(FileLinkFormatter::class)` for symfony/var-dumper's
//! `CliDumper`: once [`install`] ran, each new `CliDumper` links sources
//! with a `new FileLinkFormatter()` (the `SYMFONY_IDE` format, else
//! `file://%f#L%l`), as when symfony/error-handler is installed.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use symfony_var_dumper::dumper::cli_dumper::set_file_link_formatter_class;

use super::file_link_formatter::FileLinkFormatter;

/// Installs `FileLinkFormatter` for `CliDumper`.
pub fn install() {
    set_file_link_formatter_class(Some(Arc::new(|| {
        let formatter = Mutex::new(FileLinkFormatter::new(None));
        Arc::new(move |file: &[u8], line: i64| {
            formatter
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .format(file, line)
                .map(|link| link.as_bytes().to_vec())
        })
    })));
}
