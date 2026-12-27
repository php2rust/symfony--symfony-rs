//! Port of Symfony\Component\Validator\Mapping\Loader\LoaderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/LoaderInterface.php

pub mod abstract_loader;
pub mod attribute_loader;
pub mod file_loader;
pub mod files_loader;
pub mod loader_chain;
#[cfg(feature = "property-info")]
pub mod property_info_loader;
pub mod static_method_loader;
#[cfg(feature = "xml")]
pub mod xml_file_loader;
#[cfg(feature = "xml")]
pub mod xml_files_loader;
#[cfg(feature = "yaml")]
pub mod yaml_file_loader;
#[cfg(feature = "yaml")]
pub mod yaml_files_loader;

use std::sync::Arc;

pub use abstract_loader::AbstractLoader;
pub use attribute_loader::AttributeLoader;
pub use files_loader::FilesLoader;
pub use loader_chain::LoaderChain;
#[cfg(feature = "property-info")]
pub use property_info_loader::PropertyInfoLoader;
pub use static_method_loader::StaticMethodLoader;
#[cfg(feature = "xml")]
pub use xml_file_loader::XmlFileLoader;
#[cfg(feature = "xml")]
pub use xml_files_loader::xml_files_loader;
#[cfg(feature = "yaml")]
pub use yaml_file_loader::YamlFileLoader;
#[cfg(feature = "yaml")]
pub use yaml_files_loader::yaml_files_loader;

use crate::exception::Error;
use crate::mapping::class_metadata::ClassMetadata;

/// `schema/validation.schema.json`: the JSON Schema of the YAML files that
/// `YamlFileLoader` reads.
pub const YAML_SCHEMA: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/schema/validation.schema.json"
));

/// `LoaderInterface`: fills the metadata of a class.
pub trait LoaderInterface: Send + Sync {
    /// `loadClassMetadata($metadata)`: whether the loader loaded anything.
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error>;

    /// `getMappedClasses()` of the loaders that have it
    /// (`method_exists($loader, 'getMappedClasses')`): the XML, YAML and
    /// attribute loaders. `None` for the others.
    ///
    /// # Errors
    ///
    /// What reading the mapping file throws.
    fn mapped_classes(&self) -> Option<Result<Vec<String>, Error>> {
        None
    }

    /// `getLoaders()` of a `LoaderChain` (`$loader instanceof
    /// LoaderChain`, also a `FilesLoader`); `None` for the others.
    fn chained_loaders(&self) -> Option<&[Arc<dyn LoaderInterface>]> {
        None
    }
}
