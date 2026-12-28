//! Port of
//! Symfony\Component\ObjectMapper\Metadata\ObjectMapperMetadataFactoryInterface.php:
//! creates the mapping metadata of an object or one of its properties.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/ObjectMapperMetadataFactoryInterface.php

use php2rs_compatibility_tools::value::{Object, PhpArray};

use crate::exception::Result;
use crate::metadata::Mapping;

/// `ObjectMapperMetadataFactoryInterface`.
pub trait ObjectMapperMetadataFactoryInterface: Send + Sync {
    /// `create($object, $property, $context)`: the mappings of the class
    /// (`property` is `None`) or of one property.
    ///
    /// # Errors
    ///
    /// A `MappingException` when the class cannot be reflected, or what
    /// the factory throws.
    fn create(
        &self,
        object: &Object,
        property: Option<&str>,
        context: &PhpArray,
    ) -> Result<Vec<Mapping>>;
}
