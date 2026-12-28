//! Port of Symfony\Component\Translation\Dumper\YamlFileDumper.php:
//! `Yaml::dump()` of the messages, expanded to a tree with `as_tree`, inline
//! from the `inline` option's level.
//!
//! `Yaml::dump()` fails only for values a catalogue does not hold
//! (objects); such a failure would be a `RuntimeException` here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Dumper/YamlFileDumper.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_yaml::Flags;

use super::file_dumper::{DEFAULT_RELATIVE_PATH_TEMPLATE, FileDumper, option};
use super::relative_path_template;
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;
use crate::util::ArrayConverter;

/// `YamlFileDumper`.
#[derive(Debug, Clone)]
pub struct YamlFileDumper {
    relative_path_template: String,
    extension: String,
}

impl Default for YamlFileDumper {
    fn default() -> Self {
        Self::new("yml")
    }
}

relative_path_template!(YamlFileDumper);

impl YamlFileDumper {
    /// `new YamlFileDumper($extension)`.
    pub fn new(extension: &str) -> Self {
        Self {
            relative_path_template: DEFAULT_RELATIVE_PATH_TEMPLATE.to_owned(),
            extension: extension.to_owned(),
        }
    }
}

impl FileDumper for YamlFileDumper {
    fn format_catalogue(
        &self,
        messages: &MessageCatalogue,
        domain: &[u8],
        options: &PhpArray,
    ) -> Result<Vec<u8>, Error> {
        let mut data = messages.all(Some(domain));

        if option(options, "as_tree").is_some_and(Value::is_truthy) {
            data = ArrayConverter::expand_to_tree(&data);
        }

        let inline = option(options, "inline")
            .map(php2rs_compatibility_tools::value::ops::to_int)
            .filter(|inline| *inline > 0)
            .unwrap_or(2);
        symfony_yaml::dump(&Value::Array(data), inline, 4, Flags(0))
            .map(|dumped| dumped.as_bytes().to_vec())
            .map_err(|e| Error::new(Class::Runtime, e.message()))
    }

    fn get_extension(&self) -> &str {
        &self.extension
    }

    fn relative_path_template(&self) -> &str {
        &self.relative_path_template
    }
}
