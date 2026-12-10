//! Port of Symfony\Component\Validator\Mapping\Loader\XmlFilesLoader.php:
//! a [`FilesLoader`] with a [`XmlFileLoader`] per file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/XmlFilesLoader.php

use std::sync::Arc;

use crate::mapping::loader::files_loader::FilesLoader;
use crate::mapping::loader::xml_file_loader::XmlFileLoader;

/// `new XmlFilesLoader($paths)`.
pub fn xml_files_loader(paths: &[String]) -> FilesLoader {
    FilesLoader::new(paths, |file| Arc::new(XmlFileLoader::new(file)))
}
