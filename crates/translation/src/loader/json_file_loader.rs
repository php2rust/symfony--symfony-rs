//! Port of Symfony\Component\Translation\Loader\JsonFileLoader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/JsonFileLoader.php

use std::path::Path;

use php_value::{PhpArray, Value};

use super::file_loader::{FileLoader, contents, file_loader_interface};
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
    fn load_resource(&self, _resource: &[u8], path: &Path) -> Result<Value, Error> {
        let data = contents(path);
        // `if ($data = file_get_contents(...))`: `""` and `"0"` are falsy.
        if data.is_empty() || data == b"0" {
            return Ok(Value::Array(PhpArray::new()));
        }
        json_decode(&data).map_err(|e| {
            Error::new(
                Class::InvalidResource,
                format!("Error parsing JSON: {}", json_error_message(e)),
            )
        })
    }
}

file_loader_interface!(JsonFileLoader);
