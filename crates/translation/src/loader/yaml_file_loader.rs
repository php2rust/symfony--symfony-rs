//! Port of Symfony\Component\Translation\Loader\YamlFileLoader.php: a YAML
//! file read with symfony-yaml's parser (`Yaml::PARSE_CONSTANT`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/YamlFileLoader.php

use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_yaml::{Environment, Flags, Parser};

use super::file_loader::{FileLoader, contents, file_loader_interface};
use super::local::{is_wrapped, quoted};
use crate::exception::{Class, Error};

/// `YamlFileLoader`.
#[derive(Clone, Debug, Default)]
pub struct YamlFileLoader {
    environment: Option<Arc<Environment>>,
}

impl YamlFileLoader {
    pub fn new() -> Self {
        Self::default()
    }

    /// The parser's environment, for `!php/const` and `!php/enum` tags of
    /// the program's constants and enums (PHP looks them up at run time).
    #[must_use]
    pub fn with_yaml_environment(mut self, environment: Arc<Environment>) -> Self {
        self.environment = Some(environment);
        self
    }
}

impl FileLoader for YamlFileLoader {
    fn load_resource(&self, resource: &[u8], path: &Path) -> Result<Value, Error> {
        let mut parser = match &self.environment {
            Some(environment) => Parser::with_environment(Arc::clone(environment)),
            None => Parser::new(),
        };
        let filename = path.to_string_lossy();
        let messages = if is_wrapped(path) {
            parser.parse(&contents(path), Flags::PARSE_CONSTANT)
        } else {
            parser.parse_file(&filename, Flags::PARSE_CONSTANT)
        }
        .map_err(|e| {
            let mut message = quoted("The file \"", resource, "\" does not contain valid YAML: ");
            message.extend_from_slice(e.get_message().as_bytes());
            Error::new(Class::InvalidResource, message)
        })?;
        match messages {
            Value::Null => Ok(Value::Array(PhpArray::new())),
            Value::Array(array) => Ok(Value::Array(array)),
            _ => Err(Error::new(
                Class::InvalidResource,
                quoted("Unable to load file \"", resource, "\"."),
            )),
        }
    }
}

file_loader_interface!(YamlFileLoader);
