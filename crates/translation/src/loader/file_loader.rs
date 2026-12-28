//! Port of Symfony\Component\Translation\Loader\FileLoader.php: a local
//! file's messages (the subclass reads them), loaded as `ArrayLoader`
//! loads an array, with a `FileResource` for the file.
//!
//! Whether a resource is local and exists follows PHP's stream wrappers as
//! the XLIFF loader reads them (`stream_is_local()`, `file_exists()`); a
//! `phar://` URL into an existing archive is refused ([`Class::Refused`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/FileLoader.php

use std::path::{Path, PathBuf};
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_config::resource::FileResource;

use super::array_loader::ArrayLoader;
use super::local::{Location, locate, quoted};
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;

/// `FileLoader`'s abstract `loadResource()`.
pub trait FileLoader: Send + Sync {
    /// `loadResource($resource)`: what the file holds; `null` is an empty
    /// resource, another value that is not an array is refused.
    fn load_resource(&self, resource: &[u8], path: &Path) -> Result<Value, Error>;
}

/// The local path of a resource, as `FileLoader::load()` checks it.
pub(crate) fn local_path(resource: &[u8]) -> Result<PathBuf, Error> {
    match locate(resource) {
        Location::Remote => Err(Error::new(
            Class::InvalidResource,
            quoted("This is not a local file \"", resource, "\"."),
        )),
        Location::Absent => Err(not_found(resource)),
        Location::Phar => Err(Error::new(
            Class::Refused,
            quoted("phar archive \"", resource, "\" is not read"),
        )),
        Location::Path(p) => {
            if std::fs::metadata(&p).is_err() {
                return Err(not_found(resource));
            }
            Ok(p)
        }
    }
}

fn not_found(resource: &[u8]) -> Error {
    Error::new(
        Class::NotFoundResource,
        quoted("File \"", resource, "\" not found."),
    )
}

/// The exception for a resource that is not an array.
pub(super) fn unable_to_load(resource: &[u8]) -> Error {
    Error::new(
        Class::InvalidResource,
        quoted("Unable to load file \"", resource, "\"."),
    )
}

/// `FileLoader::load()`.
pub fn load_file(
    loader: &dyn FileLoader,
    resource: &[u8],
    locale: &[u8],
    domain: &[u8],
) -> Result<MessageCatalogue, Error> {
    let path = local_path(resource)?;
    let file = FileResource::new(resource)
        .map_err(|e| Error::new(Class::Config(Box::new(e.clone())), e.get_message()))?;
    let messages = match loader.load_resource(resource, &path)? {
        Value::Null => php2rs_compatibility_tools::value::PhpArray::new(),
        Value::Array(array) => array,
        _ => return Err(unable_to_load(resource)),
    };
    let catalogue = ArrayLoader::load_array(&messages, locale, domain);
    catalogue.add_resource(Arc::new(file));
    Ok(catalogue)
}

/// A file loader is a `LoaderInterface`.
macro_rules! file_loader_interface {
    ($loader:ty) => {
        impl $crate::loader::LoaderInterface for $loader {
            fn load(
                &self,
                resource: &[u8],
                locale: &[u8],
                domain: &[u8],
            ) -> Result<$crate::message_catalogue::MessageCatalogue, $crate::exception::Error> {
                $crate::loader::file_loader::load_file(self, resource, locale, domain)
            }
        }
    };
}
pub(crate) use file_loader_interface;

/// `file_get_contents()` of a checked path; a read error is PHP's warning
/// and `false`, which the loaders treat as an empty file.
pub(crate) fn contents(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_default()
}
