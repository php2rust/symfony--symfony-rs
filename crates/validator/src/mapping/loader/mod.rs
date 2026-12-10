//! Port of Symfony\Component\Validator\Mapping\Loader\LoaderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/LoaderInterface.php

pub mod attribute_loader;
pub mod loader_chain;
pub mod static_method_loader;

pub use attribute_loader::AttributeLoader;
pub use loader_chain::LoaderChain;
pub use static_method_loader::StaticMethodLoader;

use crate::exception::Error;
use crate::mapping::class_metadata::ClassMetadata;

/// `LoaderInterface`: fills the metadata of a class.
pub trait LoaderInterface: Send + Sync {
    /// `loadClassMetadata($metadata)`: whether the loader loaded anything.
    fn load_class_metadata(&self, metadata: &mut ClassMetadata) -> Result<bool, Error>;
}
