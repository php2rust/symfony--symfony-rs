//! Port of Symfony\Component\Routing\Loader\YamlFileLoader.php: loads a
//! YAML routing file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Loader/YamlFileLoader.php

use std::sync::{Arc, PoisonError, RwLock, Weak};

use php2rs_compatibility_tools::value::Value;
use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::loader::{FileLoader, LoaderInterface, LoaderResolverInterface};
use symfony_config::resource::FileResource;
use symfony_config::{Error as ConfigError, Located};
use symfony_finder::fs;
use symfony_yaml::{Flags, ParseException, Parser};

use super::content_loader_trait::ContentLoader;
use super::php_file_loader::no_type;
use super::{invalid_argument, string_of};
use crate::route_collection::{RouteCollection, RouteCollectionObject};

/// `YamlFileLoader::class`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\Loader\\YamlFileLoader";

/// `YamlFileLoader`.
pub struct YamlFileLoader {
    file: FileLoader,
    yaml_parser: RwLock<Option<ParseFile>>,
}

/// `Yaml\Parser::parseFile($filename, $flags)`.
pub type ParseFile = Arc<dyn Fn(&str, Flags) -> Result<Value, ParseException> + Send + Sync>;

/// The URL wrappers of PHP that are not local.
const REMOTE: [&[u8]; 5] = [b"http", b"https", b"ftp", b"ftps", b"data"];

/// `stream_is_local($file)`: not a URL of one of PHP's remote wrappers.
/// A wrapper that the program registers, such as the one of the embedded
/// files, is local.
fn is_local(file: &[u8]) -> bool {
    !fs::scheme(file).is_some_and(|scheme| REMOTE.iter().any(|r| scheme.eq_ignore_ascii_case(r)))
}

/// `new Yaml\Parser()->parseFile($path, $flags)`, also of a file that a
/// stream wrapper serves.
fn parse_file(path: &[u8], shown: &str, flags: Flags) -> Result<Value, ParseException> {
    let mut parser = Parser::new();
    if !fs::is_url(path) {
        return parser.parse_file(shown, flags);
    }
    let contents = fs::read(path).map_err(ParseException::message_only)?;
    parser.parse_contents(shown, &contents, flags)
}

impl YamlFileLoader {
    /// `new YamlFileLoader($locator, $env)`.
    pub fn new(locator: Arc<dyn FileLocatorInterface>, env: Option<&str>) -> Arc<Self> {
        Arc::new_cyclic(|this: &Weak<Self>| {
            let this: Weak<dyn LoaderInterface> = this.clone();
            Self {
                file: FileLoader::new(locator, env.map(str::as_bytes), this),
                yaml_parser: RwLock::new(None),
            }
        })
    }

    /// `$this->yamlParser`: what parses the files, in place of a new
    /// `Yaml\Parser`.
    pub fn set_yaml_parser(&self, parse_file: ParseFile) {
        *self
            .yaml_parser
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(parse_file);
    }

    /// `load($file)`: the routes of the file.
    ///
    /// # Errors
    ///
    /// The file is not found, not local, not valid YAML, not an array,
    /// or holds an invalid definition.
    pub fn load_collection(&self, file: &Value) -> Result<Arc<RouteCollectionObject>, ConfigError> {
        let name = string_of(
            file,
            "Symfony\\Component\\Config\\FileLocatorInterface::locate",
            1,
            "name",
        )?;
        let path = match self.file.get_locator().locate(&name, None, true)? {
            Located::Path(p) => p,
            Located::Paths(mut p) => p.remove(0),
        };
        let shown = String::from_utf8_lossy(&path).into_owned();

        if !is_local(&path) {
            return Err(invalid_argument(format!(
                "This is not a local file \"{shown}\"."
            )));
        }

        if !fs::file_exists(&path) {
            return Err(invalid_argument(format!("File \"{shown}\" not found.")));
        }

        let mut collection = RouteCollection::new();
        collection.add_resource(Arc::new(FileResource::new(&path)?));

        let parser = self
            .yaml_parser
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let parsed_config = match parser {
            Some(parse_file) => parse_file(&shown, Flags::PARSE_CONSTANT),
            None => parse_file(&path, &shown, Flags::PARSE_CONSTANT),
        };
        let parsed_config = parsed_config.map_err(|e| {
            invalid_argument(format!(
                "The file \"{shown}\" does not contain valid YAML: {}",
                e.get_message().to_string_lossy()
            ))
        })?;

        let parsed_config = match parsed_config {
            // empty file
            Value::Null => return Ok(RouteCollectionObject::new(collection)),
            Value::Array(config) => config,
            // not an array
            _ => {
                return Err(invalid_argument(format!(
                    "The file \"{shown}\" must contain a YAML array."
                )));
            }
        };

        ContentLoader {
            file_loader: &self.file,
            class: CLASS,
        }
        .load_content(&mut collection, &parsed_config, &path, file)?;

        Ok(RouteCollectionObject::new(collection))
    }
}

impl LoaderInterface for YamlFileLoader {
    fn class(&self) -> &str {
        CLASS
    }

    fn load(&self, resource: &Value, _type: Option<&[u8]>) -> Result<Value, ConfigError> {
        self.load_collection(resource).map(|c| c.to_value())
    }

    fn supports(&self, resource: &Value, r#type: Option<&[u8]>) -> bool {
        matches!(resource, Value::String(s)
            if matches!(php2rs_compatibility_tools::value::path::pathinfo_extension(s.as_bytes()), b"yml" | b"yaml"))
            && (no_type(r#type) || r#type == Some(b"yaml"))
    }

    fn get_resolver(&self) -> Result<Arc<dyn LoaderResolverInterface>, ConfigError> {
        self.file.loader().get_resolver()
    }

    fn set_resolver(&self, resolver: Arc<dyn LoaderResolverInterface>) {
        self.file.loader().set_resolver(resolver);
    }

    fn as_file_loader(&self) -> Option<&FileLoader> {
        Some(&self.file)
    }
}
