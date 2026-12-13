//! Port of Symfony\Component\Serializer\Mapping\Loader\FileLoader.php:
//! the checks the file loaders make on their file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Loader/FileLoader.php

use crate::Result;
use crate::exception::Error;

/// `new FileLoader($file)`: the checks of the constructor.
///
/// # Errors
///
/// `MappingException` when the file does not exist or is not readable.
pub(crate) fn check_file(file: &str) -> Result<()> {
    if !std::path::Path::new(file).is_file() {
        return Err(Error::mapping(format!(
            "The mapping file \"{file}\" does not exist."
        )));
    }
    if std::fs::File::open(file).is_err() {
        return Err(Error::mapping(format!(
            "The mapping file \"{file}\" is not readable."
        )));
    }
    Ok(())
}

/// `stream_is_local($file)`: a path, or a `file://` URL.
#[cfg(feature = "yaml")]
pub(crate) fn stream_is_local(file: &str) -> bool {
    match file.split_once("://") {
        Some((scheme, _)) => scheme.eq_ignore_ascii_case("file"),
        None => true,
    }
}
