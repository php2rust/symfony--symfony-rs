//! Port of Symfony\Component\Translation\Dumper\PhpFileDumper.php: a PHP file returning the messages
//! (`var_export()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/PhpFileDumper.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::file_dumper::{DEFAULT_RELATIVE_PATH_TEMPLATE, FileDumper};
use super::relative_path_template;
use crate::exception::Error;
use crate::message_catalogue::MessageCatalogue;
use crate::php::var_export;

/// `PhpFileDumper`.
#[derive(Debug, Clone)]
pub struct PhpFileDumper {
    relative_path_template: String,
}

impl Default for PhpFileDumper {
    fn default() -> Self {
        Self {
            relative_path_template: DEFAULT_RELATIVE_PATH_TEMPLATE.to_owned(),
        }
    }
}

relative_path_template!(PhpFileDumper);

impl PhpFileDumper {
    /// `new PhpFileDumper()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl FileDumper for PhpFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let _ = options;
        let mut output = b"<?php\n\nreturn ".to_vec();
        output.extend_from_slice(&var_export(&Value::Array(messages.all(Some(domain)))));
        output.extend_from_slice(b";\n");
        Ok(output)
    }

    fn get_extension(&self) -> &'static str {
        "php"
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
