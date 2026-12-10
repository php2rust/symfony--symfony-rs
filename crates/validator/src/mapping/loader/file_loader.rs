//! Port of Symfony\Component\Validator\Mapping\Loader\FileLoader.php:
//! the checks on a mapping file before a file loader reads it.
//!
//! Paths are local file paths: `is_file()` is false for a stream
//! wrapper URL, so `stream_is_local()` cannot fail after it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/FileLoader.php

use std::path::Path;

use crate::exception::{Class, Error};

/// `new FileLoader($file)`: checks that `file` is a readable local file.
///
/// # Errors
///
/// A `MappingException` when it is not.
pub fn check_file(file: &str) -> Result<(), Error> {
    let path = Path::new(file);
    if !path.is_file() {
        return Err(Error::new(
            Class::Mapping,
            format!("The mapping file \"{file}\" does not exist."),
        ));
    }
    if std::fs::File::open(path).is_err() {
        return Err(Error::new(
            Class::Mapping,
            format!("The mapping file \"{file}\" is not readable."),
        ));
    }
    Ok(())
}
