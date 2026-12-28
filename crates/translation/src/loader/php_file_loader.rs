//! Port of Symfony\Component\Translation\Loader\PhpFileLoader.php: a PHP
//! file that returns the messages.
//!
//! A Rust program has no PHP to run: the file is read as data with
//! symfony-var-exporter's `php_file` reader (`<?php return [...];`, the
//! array of literals that translation files hold). Other PHP code is
//! refused ([`Class::Refused`], with the reader's line and column).
//! Upstream's static cache of included files (when opcache is off) is not
//! kept: the file is read again each time, with the same result.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Loader/PhpFileLoader.php

use std::path::Path;

use php2rs_compatibility_tools::value::Value;
use symfony_var_exporter::php_file::{Returned, evaluate};

use super::file_loader::{FileLoader, contents, file_loader_interface};
use super::local::quoted;
use crate::exception::{Class, Error};

/// `PhpFileLoader`.
#[derive(Clone, Copy, Debug, Default)]
pub struct PhpFileLoader;

impl FileLoader for PhpFileLoader {
    fn load_resource(&self, resource: &[u8], path: &Path) -> Result<Value, Error> {
        match evaluate(&contents(path)) {
            Ok(Returned::Value(value)) => Ok(value),
            // `require` of a file without `return` gives `1`.
            Ok(Returned::Nothing) => Ok(Value::Int(1)),
            Err(e) => {
                let mut message = quoted("PHP file \"", resource, "\" is not read: ");
                message.extend_from_slice(
                    format!("{} on line {} column {}", e.message, e.line, e.column).as_bytes(),
                );
                Err(Error::new(Class::Refused, message))
            }
        }
    }
}

file_loader_interface!(PhpFileLoader);
