//! `JsonBundleReader`: a bundle from `<path>/<locale>.json`.
//!
//! Upstream: symfony/intl Data/Bundle/Reader/JsonBundleReader.php

use std::fs;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::json::decode_assoc;

use super::BundleReader;
use crate::Error;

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
        let Ok(contents) = fs::read(&file_name) else {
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
