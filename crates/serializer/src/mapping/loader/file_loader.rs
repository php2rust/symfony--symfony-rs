//! Port of Symfony\Component\Serializer\Mapping\Loader\FileLoader.php:
//! the checks the file loaders make on their file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Loader/FileLoader.php

#[cfg(feature = "yaml")]
use php2rs_compatibility_tools::value::Value;
use symfony_finder::fs;
#[cfg(feature = "yaml")]
use symfony_yaml::{Flags, ParseException, Parser};

use crate::Result;
use crate::exception::Error;

/// `new FileLoader($file)`: the checks of the constructor.
///
/// # Errors
///
/// `MappingException` when the file does not exist or is not readable.
pub(crate) fn check_file(file: &str) -> Result<()> {
    if !fs::is_file(file.as_bytes()) {
        return Err(Error::mapping(format!(
            "The mapping file \"{file}\" does not exist."
        )));
    }
    if !fs::is_readable(file.as_bytes()) {
        return Err(Error::mapping(format!(
            "The mapping file \"{file}\" is not readable."
        )));
    }
    Ok(())
}

/// `stream_is_local($file)`: a path, a `file://` URL or a file of a
/// registered stream wrapper (`vendor://`).
#[cfg(feature = "yaml")]
pub(crate) fn stream_is_local(file: &str) -> bool {
    !fs::is_url(file.as_bytes()) || fs::file_exists(file.as_bytes())
}

/// `$yamlParser->parseFile($file, Yaml::PARSE_CONSTANT)`, where the file
/// system layer reads `file`, so that it can be a file inside the program.
#[cfg(feature = "yaml")]
pub(crate) fn parse_yaml_file(file: &str) -> std::result::Result<Value, ParseException> {
    let contents = fs::read(file.as_bytes())
        .map_err(|_| ParseException::message_only(format!("File \"{file}\" cannot be read.")))?;
    Parser::new().parse_contents(file, &contents, Flags::PARSE_CONSTANT)
}
