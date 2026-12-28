//! Port of Symfony\Component\Translation\Extractor\AbstractFileExtractor.php:
//! the files of a resource that an extractor reads (the files of a list,
//! a file, or what the extractor finds in a directory).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/AbstractFileExtractor.php

use std::path::PathBuf;

use super::Resource;
use crate::exception::{Class, Error};

/// `AbstractFileExtractor`'s abstract methods and helpers.
pub trait AbstractFileExtractor {
    /// `canBeExtracted($file)`.
    fn can_be_extracted(&self, file: &[u8]) -> Result<bool, Error>;

    /// `extractFromDirectory($resource)`.
    fn extract_from_directory(&self, resource: &Resource) -> Result<Vec<PathBuf>, Error>;

    /// `extractFiles($resource)`.
    fn extract_files(&self, resource: &Resource) -> Result<Vec<PathBuf>, Error> {
        let to_path = |file: &[u8]| {
            php2rs_compatibility_tools::value::path::to_path(file).unwrap_or_default()
        };
        match resource {
            Resource::Paths(files) => {
                let mut out = Vec::new();
                for file in files {
                    if self.can_be_extracted(file)? {
                        out.push(to_path(file));
                    }
                }
                Ok(out)
            }
            Resource::Path(file) if to_path(file).is_file() => {
                Ok(if self.can_be_extracted(file)? {
                    vec![to_path(file)]
                } else {
                    Vec::new()
                })
            }
            Resource::Path(_) => self.extract_from_directory(resource),
        }
    }

    /// `isFile($file)`.
    fn is_file(&self, file: &[u8]) -> Result<bool, Error> {
        if !php2rs_compatibility_tools::value::path::to_path(file).is_some_and(|p| p.is_file()) {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "The \"{}\" file does not exist.",
                    String::from_utf8_lossy(file)
                ),
            ));
        }
        Ok(true)
    }
}
