//! Port of Symfony\Component\Serializer\Mapping\Loader\LoaderInterface.php,
//! LoaderChainAwareInterface.php and LoaderChain.php: what fills a class's metadata.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Loader/LoaderInterface.php Mapping/Loader/LoaderChain.php Mapping/Loader/LoaderChainAwareInterface.php

pub(crate) mod accessor_collision_resolver;
mod attribute_loader;
#[cfg(any(feature = "xml-mapping", feature = "yaml"))]
mod file_loader;
#[cfg(feature = "xml-mapping")]
mod xml_file_loader;
#[cfg(feature = "yaml")]
mod yaml_file_loader;

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

pub use attribute_loader::{AttributeLoader, DiscriminatorMapTypes};
#[cfg(feature = "xml-mapping")]
pub use xml_file_loader::XmlFileLoader;
#[cfg(feature = "yaml")]
pub use yaml_file_loader::YamlFileLoader;

use crate::Result;
use crate::exception::Error;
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

    /// The loader as a [`LoaderChainAwareInterface`]
    /// (`$loader instanceof LoaderChainAwareInterface`): `None` for the
    /// others.
    fn as_chain_aware(&self) -> Option<&dyn LoaderChainAwareInterface> {
        None
    }

    /// `getLoaders()` of a `LoaderChain`: `None` for the other loaders.
    fn chained_loaders(&self) -> Option<&[Arc<dyn LoaderInterface>]> {
        None
    }
}

/// `schema/serialization.schema.json`: the JSON Schema of the YAML files that
/// `YamlFileLoader` reads.
pub const YAML_SCHEMA: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/schema/serialization.schema.json"
));

/// `LoaderChainAwareInterface`: a loader that can defer work until all
/// the loaders of a chain have run.
///
/// This is useful when a loader contributes metadata that another loader
/// may provide later in the chain. A loader that is used directly keeps
/// its immediate validation.
pub trait LoaderChainAwareInterface: LoaderInterface {
    /// `prepareLoading($metadata)`.
    fn prepare_loading(&self, metadata: &ClassMetadata);

    /// A loader of the chain failed, so `finalizeLoading($metadata)` will
    /// not run: forgets the metadata, as PHP's `\WeakMap` does when it is
    /// destroyed.
    fn cancel_loading(&self, _metadata: &ClassMetadata) {}

    /// `finalizeLoading($metadata)`.
    ///
    /// # Errors
    ///
    /// `MappingException` for invalid mapping.
    fn finalize_loading(&self, metadata: &mut ClassMetadata) -> Result<()>;
}

/// `LoaderChain`: runs every loader, except the ones that declared which
/// classes they map when the class is not one of these.
pub struct LoaderChain {
    loaders: Vec<Arc<dyn LoaderInterface>>,
    /// The position of a loader => the classes it maps.
    mapped_classes: Vec<(usize, HashSet<String>)>,
}

impl fmt::Debug for LoaderChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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

    /// `new LoaderChain($loaders, $mappedClasses)`: for the position of a
    /// loader, the classes it maps.
    ///
    /// # Errors
    ///
    /// `MappingException` for a position that has no loader.
    pub fn with_mapped_classes<C: Into<String>>(
        loaders: Vec<Arc<dyn LoaderInterface>>,
        mapped_classes: impl IntoIterator<Item = (usize, Vec<C>)>,
    ) -> Result<Self> {
        let mapped_classes = mapped_classes
            .into_iter()
            .map(|(key, classes)| {
                if key >= loaders.len() {
                    return Err(Self::not_in_chain(&key.to_string()));
                }
                Ok((key, classes.into_iter().map(Into::into).collect()))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            loaders,
            mapped_classes,
        })
    }

    /// The exception for the mapped classes of a loader that is not in
    /// the chain.
    pub(crate) fn not_in_chain(key: &str) -> Error {
        Error::mapping(format!(
            "Mapped classes are declared for loader \"{key}\", which is not part of the chain."
        ))
    }

    /// `getLoaders()`.
    pub fn get_loaders(&self) -> &[Arc<dyn LoaderInterface>] {
        &self.loaders
    }
}

/// Runs the loaders and finishes the ones that deferred work.
fn load_all(
    loaders: &[&Arc<dyn LoaderInterface>],
    class_metadata: &mut ClassMetadata,
) -> Result<bool> {
    let mut success = false;
    for loader in loaders {
        success = loader.load_class_metadata(class_metadata)? || success;
    }

    for loader in loaders.iter().filter_map(|l| l.as_chain_aware()) {
        loader.finalize_loading(class_metadata)?;
    }
    Ok(success)
}

impl LoaderInterface for LoaderChain {
    fn load_class_metadata(&self, class_metadata: &mut ClassMetadata) -> Result<bool> {
        let class = class_metadata.get_name();
        let loaders: Vec<&Arc<dyn LoaderInterface>> = self
            .loaders
            .iter()
            .enumerate()
            .filter(|(position, _)| {
                self.mapped_classes
                    .iter()
                    .all(|(key, classes)| key != position || classes.contains(class))
            })
            .map(|(_, loader)| loader)
            .collect();

        for loader in loaders.iter().filter_map(|l| l.as_chain_aware()) {
            loader.prepare_loading(class_metadata);
        }

        let result = load_all(&loaders, class_metadata);
        if result.is_err() {
            for loader in loaders.iter().filter_map(|l| l.as_chain_aware()) {
                loader.cancel_loading(class_metadata);
            }
        }
        result
    }

    fn chained_loaders(&self) -> Option<&[Arc<dyn LoaderInterface>]> {
        Some(&self.loaders)
    }
}
