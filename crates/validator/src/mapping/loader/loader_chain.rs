//! Port of Symfony\Component\Validator\Mapping\Loader\LoaderChain.php:
//! runs several loaders on the same metadata.
//!
//! PHP checks at run time that each entry implements `LoaderInterface`;
//! here the type says so.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/LoaderChain.php

use std::sync::Arc;

use crate::exception::Error;
use crate::mapping::class_metadata::ClassMetadata;
use crate::mapping::loader::LoaderInterface;

/// `LoaderChain`.
#[derive(Clone)]
pub struct LoaderChain {
    loaders: Vec<Arc<dyn LoaderInterface>>,
}

impl std::fmt::Debug for LoaderChain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoaderChain")
            .field("loaders", &self.loaders.len())
            .finish()
    }
}

impl LoaderChain {
    /// `new LoaderChain($loaders)`.
    pub fn new(loaders: Vec<Arc<dyn LoaderInterface>>) -> Self {
        Self { loaders }
    }

    /// `getLoaders()`.
    pub fn get_loaders(&self) -> &[Arc<dyn LoaderInterface>] {
        &self.loaders
    }
}

impl LoaderInterface for LoaderChain {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        let mut success = false;
        for loader in &self.loaders {
            success = loader.load_class_metadata(metadata)? || success;
        }
        Ok(success)
    }

    fn chained_loaders(&self) -> Option<&[Arc<dyn LoaderInterface>]> {
        Some(&self.loaders)
    }
}
