//! Port of Symfony\Component\Translation\Loader\IniFileLoader.php:
//! `parse_ini_file($resource, true)` (see [`crate::php::ini`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/IniFileLoader.php

use std::path::Path;

use php_value::Value;

use super::file_loader::{FileLoader, contents, file_loader_interface};
use crate::exception::{Class, Error};
use crate::php::ini::parse_ini;

/// `IniFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IniFileLoader;

impl FileLoader for IniFileLoader {
    fn load_resource(&self, _resource: &[u8], path: &Path) -> Result<Value, Error> {
        // `false` (a syntax error) returned for `: array` is a TypeError.
        parse_ini(&contents(path), false).map(Value::Array).ok_or_else(|| {
            Error::new(
                Class::TypeError,
                "Symfony\\Component\\Translation\\Loader\\IniFileLoader::loadResource(): Return value must be of type array, false returned",
            )
        })
    }
}

file_loader_interface!(IniFileLoader);
