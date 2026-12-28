//! Port of Symfony\Component\Translation\Loader\IcuResFileLoader.php and
//! IcuDatFileLoader.php: ICU resource bundles (a directory of `.res`
//! files, or a `.dat` package).
//!
//! The resource is checked as upstream checks it (`stream_is_local()`,
//! then `is_dir()` or `file_exists()` of `$resource.'.dat'`). The bundle is
//! read by this crate's `\ResourceBundle` (`loader::resource_bundle`); a
//! bundle ICU would not open is upstream's "Cannot load resource", and a
//! part of the format the reader does not read is refused
//! (`Class::Refused`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/IcuResFileLoader.php Loader/IcuDatFileLoader.php

use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_config::resource::ResourceInterface;
use symfony_config::resource::directory_resource::DirectoryResource;
use symfony_config::resource::file_resource::FileResource;

use super::local::{Location, locate, quoted};
use super::resource_bundle::{self, Failure, Item, Key};
use super::xliff_file_loader::LoaderInterface;
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;

fn not_local(resource: &[u8]) -> Error {
    Error::new(
        Class::InvalidResource,
        quoted("This is not a local file \"", resource, "\"."),
    )
}

fn not_found(resource: &[u8]) -> Error {
    Error::new(
        Class::NotFoundResource,
        quoted("File \"", resource, "\" not found."),
    )
}

/// `new \ResourceBundle($locale, $resource)` and `flatten($rb)`.
fn load_bundle(resource: &[u8], path: &Path, locale: &[u8]) -> Result<PhpArray, Error> {
    let items =
        resource_bundle::open(&String::from_utf8_lossy(locale), path).map_err(|failure| {
            match failure {
                Failure::NotLoaded => Error::new(
                    Class::InvalidResource,
                    quoted("Cannot load resource \"", resource, "\"."),
                ),
                Failure::Unsupported(what) => Error::new(
                    Class::Refused,
                    format!("Not supported by this port: {what}"),
                ),
            }
        })?;
    let mut messages = PhpArray::new();
    flatten(&items, &mut messages, None);
    Ok(messages)
}

/// `flatten($rb, $messages, $path)`: `key { key2 { key3 { "value" } } }`
/// becomes `'key.key2.key3' => 'value'`.
fn flatten(items: &[(Key, Item)], messages: &mut PhpArray, path: Option<&PhpString>) {
    for (key, value) in items {
        let key = match key {
            Key::Name(name) => Value::string(name.as_str()),
            Key::Index(i) => Value::Int(*i),
        };
        // $nodePath = $path ? $path.'.'.$key : $key;
        let node_path = match path {
            Some(path) if Value::String(path.clone()).is_truthy() => {
                let mut joined = path.as_bytes().to_vec();
                joined.push(b'.');
                joined.extend_from_slice(key.to_php_string().unwrap_or_default().as_bytes());
                Value::string(PhpString::new(joined))
            }
            _ => key,
        };
        let node_key = node_path.to_php_string().unwrap_or_default();
        match value {
            Item::Bundle(children) => flatten(children, messages, Some(&node_key)),
            Item::String(bytes) => {
                messages.insert(
                    php2rs_compatibility_tools::value::Key::from_bytes(node_key.as_bytes()),
                    Value::string(PhpString::new(bytes.clone())),
                );
            }
            Item::Int(i) => {
                messages.insert(
                    php2rs_compatibility_tools::value::Key::from_bytes(node_key.as_bytes()),
                    Value::Int(*i),
                );
            }
            Item::IntVector(values) => {
                messages.insert(
                    php2rs_compatibility_tools::value::Key::from_bytes(node_key.as_bytes()),
                    Value::Array(PhpArray::list(values.iter().map(|&v| Value::Int(v)))),
                );
            }
        }
    }
}

/// `new MessageCatalogue($locale)`, `add($messages, $domain)` and the
/// resource.
fn catalogue(
    messages: &PhpArray,
    locale: &[u8],
    domain: &[u8],
    resource: Arc<dyn ResourceInterface>,
) -> MessageCatalogue {
    let catalogue = MessageCatalogue::new(locale, PhpArray::new());
    catalogue.add(messages, domain);
    catalogue.add_resource(resource);
    catalogue
}

fn config_error(e: &symfony_config::Error) -> Error {
    Error::new(Class::Config(Box::new(e.clone())), e.get_message())
}

/// `IcuResFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcuResFileLoader;

impl LoaderInterface for IcuResFileLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        let path = match locate(resource) {
            Location::Remote => return Err(not_local(resource)),
            Location::Path(path) if path.is_dir() => path,
            Location::Absent | Location::Phar | Location::Path(_) => {
                return Err(not_found(resource));
            }
        };
        let directory = DirectoryResource::new(resource, None).map_err(|e| config_error(&e))?;
        let messages = load_bundle(resource, &path, locale)?;
        Ok(catalogue(&messages, locale, domain, Arc::new(directory)))
    }
}

/// `IcuDatFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcuDatFileLoader;

impl LoaderInterface for IcuDatFileLoader {
    fn load(
        &self,
        resource: &[u8],
        locale: &[u8],
        domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        let mut dat = resource.to_vec();
        dat.extend_from_slice(b".dat");
        match locate(&dat) {
            Location::Remote => return Err(not_local(resource)),
            Location::Path(path) if path.exists() => {}
            Location::Absent | Location::Phar | Location::Path(_) => {
                return Err(not_found(resource));
            }
        }
        let file = FileResource::new(&dat).map_err(|e| config_error(&e))?;
        let Location::Path(path) = locate(resource) else {
            return Err(not_found(resource));
        };
        let messages = load_bundle(resource, &path, locale)?;
        Ok(catalogue(&messages, locale, domain, Arc::new(file)))
    }
}
