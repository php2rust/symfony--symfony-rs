//! Port of Symfony\Component\Translation\Loader\JsonFileLoader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/JsonFileLoader.php

use std::path::Path;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::file_loader::{FileLoader, contents, file_loader_interface, unable_to_load};
use crate::exception::{Class, Error};
use crate::php::{JsonError, json_decode};

/// `JsonFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct JsonFileLoader;

/// `getJSONErrorMessage()`.
const fn json_error_message(error: JsonError) -> &'static str {
    match error {
        JsonError::Depth => "Maximum stack depth exceeded",
        JsonError::CtrlChar => "Unexpected control character found",
        JsonError::Syntax => "Syntax error, malformed JSON",
        JsonError::Utf8 => "Malformed UTF-8 characters, possibly incorrectly encoded",
    }
}

impl FileLoader for JsonFileLoader {
    fn load_resource(&self, resource: &[u8], path: &Path) -> Result<Value, Error> {
        let data = contents(path);
        if data.is_empty() {
            return Ok(Value::Array(PhpArray::new()));
        }
        match json_decode(&data) {
            Ok(messages @ Value::Array(_)) => Ok(messages),
            Ok(_) => Err(unable_to_load(resource)),
            Err(e) => Err(Error::new(
                Class::InvalidResource,
                format!("Error parsing JSON: {}", json_error_message(e)),
            )),
        }
    }
}

file_loader_interface!(JsonFileLoader);
