//! Port of Symfony\Component\Validator\Mapping\Loader\FileLoader.php:
//! the checks on a mapping file before a file loader reads it.
//!
//! A file is a local path or a URL of a registered stream wrapper
//! (`vendor://`, the files of a package inside the program). `is_file()`
//! is false for a remote URL, so `stream_is_local()` cannot fail after it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/FileLoader.php

#[cfg(feature = "yaml")]
use php2rs_compatibility_tools::value::Value;
use symfony_finder::fs;
#[cfg(feature = "yaml")]
use symfony_yaml::{Flags, ParseException, Parser};

use crate::exception::{Class, Error};

/// `new FileLoader($file)`: checks that `file` is a readable local file.
///
/// # Errors
///
/// A `MappingException` when it is not.
pub fn check_file(file: &str) -> Result<(), Error> {
    if !fs::is_file(file.as_bytes()) {
        return Err(Error::new(
            Class::Mapping,
            format!("The mapping file \"{file}\" does not exist."),
        ));
    }
    if !fs::is_readable(file.as_bytes()) {
        return Err(Error::new(
            Class::Mapping,
            format!("The mapping file \"{file}\" is not readable."),
        ));
    }
    Ok(())
}

/// `$yamlParser->parseFile($file, Yaml::PARSE_CONSTANT)`, where the file
/// system layer reads `file`, so that it can be a file inside the program.
#[cfg(feature = "yaml")]
pub(crate) fn parse_yaml_file(file: &str) -> std::result::Result<Value, ParseException> {
    let contents = fs::read(file.as_bytes())
        .map_err(|_| ParseException::message_only(format!("File \"{file}\" cannot be read.")))?;
    Parser::new().parse_contents(file, &contents, Flags::PARSE_CONSTANT)
}
