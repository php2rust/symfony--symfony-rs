//! Port of Symfony\Component\Validator\Mapping\Factory\MetadataFactoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Factory/MetadataFactoryInterface.php

pub mod black_hole_metadata_factory;
pub mod lazy_loading_metadata_factory;
pub mod metadata_cache;
pub mod shared_metadata_factory;

pub use black_hole_metadata_factory::BlackHoleMetadataFactory;
pub use lazy_loading_metadata_factory::LazyLoadingMetadataFactory;
pub use metadata_cache::{ClassMetadataObject, MetadataCache};
use php2rs_compatibility_tools::value::Value;
pub use shared_metadata_factory::SharedMetadataFactory;

use crate::exception::Error;
use crate::mapping::MetadataRef;

/// `MetadataFactoryInterface`: the metadata of a value (an object, or a
/// class name as a string).
pub trait MetadataFactoryInterface: Send + Sync {
    /// `getMetadataFor($value)`.
    fn get_metadata_for(&self, value: &Value) -> Result<MetadataRef, Error>;

    /// `hasMetadataFor($value)`.
    fn has_metadata_for(&self, value: &Value) -> bool;
}
