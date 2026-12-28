//! Port of Symfony\Component\Translation\Loader\IniFileLoader.php:
//! `parse_ini_file($resource, true)` (see [`crate::php::ini`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/IniFileLoader.php

use std::path::Path;

use php2rs_compatibility_tools::value::Value;

use super::file_loader::{FileLoader, contents, file_loader_interface, unable_to_load};
use crate::exception::Error;
use crate::php::ini::parse_ini;

/// `IniFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IniFileLoader;

impl FileLoader for IniFileLoader {
    fn load_resource(&self, resource: &[u8], path: &Path) -> Result<Value, Error> {
        parse_ini(&contents(path))
            .map(Value::Array)
            .ok_or_else(|| unable_to_load(resource))
    }
}

file_loader_interface!(IniFileLoader);
