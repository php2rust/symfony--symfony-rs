//! Port of Symfony\Component\Translation\Loader\IcuResFileLoader.php and
//! IcuDatFileLoader.php: ICU resource bundles (a directory of `.res`
//! files, or a `.dat` file).
//!
//! The resource is checked as upstream checks it (`stream_is_local()`,
//! then `is_dir()` or `file_exists()` of `$resource.'.dat'`). Reading a
//! bundle needs the intl extension's `ResourceBundle`, which this port
//! (like the recorded PHP, built without intl) does not have: the loaders
//! then throw PHP's `\Error` for the missing class, which upstream's
//! `catch (\Exception)` lets through.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/IcuResFileLoader.php Loader/IcuDatFileLoader.php

use super::local::{Location, locate, quoted};
use super::xliff_file_loader::LoaderInterface;
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;

/// `new \ResourceBundle(...)` without the intl extension.
fn no_resource_bundle() -> Error {
    Error::new(Class::PhpError, "Class \"ResourceBundle\" not found")
}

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

/// `IcuResFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcuResFileLoader;

impl LoaderInterface for IcuResFileLoader {
    fn load(
        &self,
        resource: &[u8],
        _locale: &[u8],
        _domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        match locate(resource) {
            Location::Remote => Err(not_local(resource)),
            Location::Path(path) if path.is_dir() => Err(no_resource_bundle()),
            Location::Absent | Location::Phar | Location::Path(_) => Err(not_found(resource)),
        }
    }
}

/// `IcuDatFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcuDatFileLoader;

impl LoaderInterface for IcuDatFileLoader {
    fn load(
        &self,
        resource: &[u8],
        _locale: &[u8],
        _domain: &[u8],
    ) -> Result<MessageCatalogue, Error> {
        let mut dat = resource.to_vec();
        dat.extend_from_slice(b".dat");
        match locate(&dat) {
            Location::Remote => Err(not_local(resource)),
            Location::Path(path) if path.exists() => Err(no_resource_bundle()),
            Location::Absent | Location::Phar | Location::Path(_) => Err(not_found(resource)),
        }
    }
}
