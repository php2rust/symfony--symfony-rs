//! Port of Symfony\Component\Validator\Mapping\Loader\YamlFilesLoader.php:
//! a [`FilesLoader`] with a [`YamlFileLoader`] per file.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/YamlFilesLoader.php

use std::sync::Arc;

use crate::mapping::loader::files_loader::FilesLoader;
use crate::mapping::loader::yaml_file_loader::YamlFileLoader;

/// `new YamlFilesLoader($paths)`.
pub fn yaml_files_loader(paths: &[String]) -> FilesLoader {
    FilesLoader::new(paths, |file| Arc::new(YamlFileLoader::new(file)))
}
