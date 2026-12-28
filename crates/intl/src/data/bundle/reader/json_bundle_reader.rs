//! `JsonBundleReader`: a bundle from `<path>/<locale>.json`.
//!
//! Upstream: symfony/intl Data/Bundle/Reader/JsonBundleReader.php

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::sync::LazyLock;

use include_dir::{Dir, include_dir};
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::json::decode_assoc;

use super::BundleReader;
use crate::Error;
use crate::intl::Intl;

/// The files of [`Intl::get_data_directory()`], as they were when this crate
/// was compiled.
static DATA: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/Resources/data");

/// The files of [`DATA`] by name (`languages/en.json`): `Dir::get_file()`
/// compares the name with that of each file.
static DATA_FILES: LazyLock<HashMap<&'static str, &'static [u8]>> = LazyLock::new(|| {
    DATA.dirs()
        .flat_map(Dir::files)
        .filter_map(|file| Some((file.path().to_str()?, file.contents())))
        .collect()
});

/// The contents of a file: a compiled-in one in the data directory of this
/// crate, one of the file system elsewhere.
fn contents(file_name: &str) -> Option<Cow<'static, [u8]>> {
    let data_file = file_name
        .strip_prefix(Intl::get_data_directory())
        .and_then(|name| name.strip_prefix('/'));
    match data_file {
        Some(name) => DATA_FILES.get(name).copied().map(Cow::Borrowed),
        None => fs::read(file_name).ok().map(Cow::Owned),
    }
}

/// `JsonBundleReader`.
#[derive(Debug, Default, Clone, Copy)]
pub struct JsonBundleReader;

impl BundleReader for JsonBundleReader {
    fn read(&mut self, path: &str, locale: &str) -> Result<Value, Error> {
        let file_name = format!("{path}/{locale}.json");
        let not_found = || {
            Error::ResourceBundleNotFound(format!(
                "The resource bundle \"{file_name}\" does not exist."
            ))
        };
        // prevent directory traversal attacks: `dirname($fileName) !== $path`
        if dirname(&file_name) != path {
            return Err(not_found());
        }
        let Some(contents) = contents(&file_name) else {
            return Err(not_found());
        };
        match decode_assoc(&contents, 512, false) {
            Ok(Value::Null) => Err(invalid(&file_name, "No error")),
            Ok(data) => Ok(data),
            Err(e) => Err(invalid(&file_name, e.message())),
        }
    }
}

fn invalid(file_name: &str, error: &str) -> Error {
    Error::Runtime(format!(
        "The resource bundle \"{file_name}\" contains invalid JSON: {error}"
    ))
}

/// PHP's `dirname()` of a path: everything before the last separator (`/`,
/// and `\` on Windows).
pub(super) fn dirname(path: &str) -> &str {
    let separator = |c: char| c == '/' || (cfg!(windows) && c == '\\');
    let trimmed = path.trim_end_matches(separator);
    trimmed
        .rfind(separator)
        .map_or(".", |i| trimmed[..i].trim_end_matches(separator))
}
