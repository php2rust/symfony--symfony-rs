//! Port of Symfony\Component\Validator\Mapping\Factory\MetadataFactoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Factory/MetadataFactoryInterface.php

use php_value::Value;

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
