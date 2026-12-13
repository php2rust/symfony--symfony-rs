//! Port of Symfony\Component\Validator\Mapping\Loader\FilesLoader.php:
//! a [`LoaderChain`] with one loader per file.
//!
//! The abstract `getFileLoaderInstance()` is the function given to
//! [`FilesLoader::new`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/FilesLoader.php

use std::sync::Arc;

use crate::exception::Error;
use crate::mapping::class_metadata::ClassMetadata;
use crate::mapping::loader::{LoaderChain, LoaderInterface};

/// `FilesLoader`.
#[derive(Debug, Clone)]
pub struct FilesLoader {
    chain: LoaderChain,
}

impl FilesLoader {
    /// `new FilesLoader($paths)`: `get_file_loader_instance` creates the
    /// loader of each path.
    pub fn new(
        paths: &[String],
        get_file_loader_instance: impl FnMut(&str) -> Arc<dyn LoaderInterface>,
    ) -> Self {
        Self {
            chain: LoaderChain::new(Self::get_file_loaders(paths, get_file_loader_instance)),
        }
    }

    /// `getFileLoaders($paths)`.
    fn get_file_loaders(
        paths: &[String],
        mut get_file_loader_instance: impl FnMut(&str) -> Arc<dyn LoaderInterface>,
    ) -> Vec<Arc<dyn LoaderInterface>> {
        paths
            .iter()
            .map(|path| get_file_loader_instance(path))
            .collect()
    }

    /// `getLoaders()`.
    pub fn get_loaders(&self) -> &[Arc<dyn LoaderInterface>] {
        self.chain.get_loaders()
    }
}

impl LoaderInterface for FilesLoader {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        self.chain.load_class_metadata(metadata)
    }

    fn chained_loaders(&self) -> Option<&[Arc<dyn LoaderInterface>]> {
        Some(self.chain.get_loaders())
    }
}
