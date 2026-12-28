//! Port of Symfony\Component\Translation\Dumper\JsonFileDumper.php: `json_encode()` of the messages
//! (`JSON_PRETTY_PRINT`, or the `json_encoding` option's flags).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/JsonFileDumper.php

use php2rs_compatibility_tools::value::json::{self, JSON_PRETTY_PRINT};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::file_dumper::{DEFAULT_RELATIVE_PATH_TEMPLATE, FileDumper, option};
use super::relative_path_template;
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;

/// `json_encode()` gave `false`: the return type's `TypeError`.
fn json_failed() -> Error {
    Error::new(
        Class::TypeError,
        "Symfony\\Component\\Translation\\Dumper\\JsonFileDumper::formatCatalogue(): Return value must be of type string, false returned",
    )
}

/// `JsonFileDumper`.
#[derive(Debug, Clone)]
pub struct JsonFileDumper {
    relative_path_template: String,
}

impl Default for JsonFileDumper {
    fn default() -> Self {
        Self {
            relative_path_template: DEFAULT_RELATIVE_PATH_TEMPLATE.to_owned(),
        }
    }
}

relative_path_template!(JsonFileDumper);

impl JsonFileDumper {
    /// `new JsonFileDumper()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl FileDumper for JsonFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let flags = option(options, "json_encoding").map_or(
            JSON_PRETTY_PRINT,
            php2rs_compatibility_tools::value::ops::to_int,
        );
        let encoded = json::encode(&Value::Array(messages.all(Some(domain))), flags, 512)
            .map_err(|_| json_failed())?;
        encoded.json.map(String::into_bytes).ok_or_else(json_failed)
    }

    fn get_extension(&self) -> &'static str {
        "json"
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
