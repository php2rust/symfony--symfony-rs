//! Port of Symfony\Component\Serializer\Mapping\Loader\LoaderInterface.php
//! and LoaderChain.php: what fills a class's metadata.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Loader/LoaderInterface.php Mapping/Loader/LoaderChain.php

pub(crate) mod accessor_collision_resolver;
mod attribute_loader;
#[cfg(any(feature = "xml-mapping", feature = "yaml"))]
mod file_loader;
#[cfg(feature = "xml-mapping")]
mod xml_file_loader;
#[cfg(feature = "yaml")]
mod yaml_file_loader;

use std::fmt;
use std::sync::Arc;

pub use attribute_loader::AttributeLoader;
#[cfg(feature = "xml-mapping")]
pub use xml_file_loader::XmlFileLoader;
#[cfg(feature = "yaml")]
pub use yaml_file_loader::YamlFileLoader;

use crate::Result;
use crate::mapping::ClassMetadata;

/// `LoaderInterface`.
pub trait LoaderInterface: Send + Sync {
    /// `loadClassMetadata($classMetadata)`: whether the loader found
    /// anything.
    ///
    /// # Errors
    ///
    /// `MappingException` for invalid mapping, and what the class's
    /// attributes throw.
    fn load_class_metadata(&self, class_metadata: &mut ClassMetadata) -> Result<bool>;

    /// `getMappedClasses()`, for the loaders that have the method
    /// (`method_exists($loader, 'getMappedClasses')`): `None` for the
    /// others.
    fn mapped_classes(&self) -> Option<Result<Vec<String>>> {
        None
    }

    /// `getLoaders()` of a `LoaderChain`: `None` for the other loaders.
    fn chained_loaders(&self) -> Option<&[Arc<dyn LoaderInterface>]> {
        None
    }
}

/// `LoaderChain`: runs every loader.
pub struct LoaderChain {
    loaders: Vec<Arc<dyn LoaderInterface>>,
}

impl fmt::Debug for LoaderChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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
    fn load_class_metadata(&self, class_metadata: &mut ClassMetadata) -> Result<bool> {
        let mut success = false;
        for loader in &self.loaders {
            success = loader.load_class_metadata(class_metadata)? || success;
        }
        Ok(success)
    }

    fn chained_loaders(&self) -> Option<&[Arc<dyn LoaderInterface>]> {
        Some(&self.loaders)
    }
}
