//! Port of Symfony\Component\Validator\Mapping\Loader\LoaderChain.php:
//! runs several loaders on the same metadata. A loader with declared
//! classes is skipped for the other classes.
//!
//! PHP checks at run time that each entry implements `LoaderInterface`;
//! here the type says so.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/LoaderChain.php

use std::collections::HashSet;
use std::sync::Arc;

use crate::exception::{Class, Error};
use crate::mapping::class_metadata::ClassMetadata;
use crate::mapping::loader::LoaderInterface;

/// `LoaderChain`.
#[derive(Clone)]
pub struct LoaderChain {
    loaders: Vec<Arc<dyn LoaderInterface>>,
    mapped_classes: MappedClasses,
}

/// The classes that a loader maps, by its position in the chain.
pub type MappedClasses = Vec<(usize, HashSet<String>)>;

impl std::fmt::Debug for LoaderChain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoaderChain")
            .field("loaders", &self.loaders.len())
            .field("mapped_classes", &self.mapped_classes)
            .finish()
    }
}

impl LoaderChain {
    /// `new LoaderChain($loaders)`.
    pub fn new(loaders: Vec<Arc<dyn LoaderInterface>>) -> Self {
        Self {
            loaders,
            mapped_classes: Vec::new(),
        }
    }

    /// `new LoaderChain($loaders, $mappedClasses)`.
    ///
    /// # Errors
    ///
    /// A `MappingException` for the classes of a loader that is not in the
    /// chain.
    pub fn with_mapped_classes(
        loaders: Vec<Arc<dyn LoaderInterface>>,
        mapped_classes: MappedClasses,
    ) -> Result<Self, Error> {
        for (key, _) in &mapped_classes {
            if *key >= loaders.len() {
                return Err(Error::new(
                    Class::Mapping,
                    format!(
                        "Mapped classes are declared for loader \"{key}\", which is not part of the chain."
                    ),
                ));
            }
        }
        Ok(Self::from_parts(loaders, mapped_classes))
    }

    /// The chain of `loaders`, each key of `mapped_classes` being one of
    /// them.
    pub(crate) const fn from_parts(
        loaders: Vec<Arc<dyn LoaderInterface>>,
        mapped_classes: MappedClasses,
    ) -> Self {
        Self {
            loaders,
            mapped_classes,
        }
    }

    /// `getLoaders()`.
    pub fn get_loaders(&self) -> &[Arc<dyn LoaderInterface>] {
        &self.loaders
    }
}

impl LoaderInterface for LoaderChain {
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error> {
        let mut success = false;
        for (key, loader) in self.loaders.iter().enumerate() {
            let skipped = self.mapped_classes.iter().any(|(loader, classes)| {
                *loader == key && !classes.contains(metadata.get_class_name())
            });
            if skipped {
                continue;
            }
            success = loader.load_class_metadata(metadata)? || success;
        }
        Ok(success)
    }

    fn chained_loaders(&self) -> Option<&[Arc<dyn LoaderInterface>]> {
        Some(&self.loaders)
    }
}
