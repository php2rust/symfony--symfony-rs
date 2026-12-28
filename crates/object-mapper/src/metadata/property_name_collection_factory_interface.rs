//! Port of
//! Symfony\Component\ObjectMapper\Metadata\PropertyNameCollectionFactoryInterface.php:
//! lists the non-static properties that a class and its parents declare.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Metadata/PropertyNameCollectionFactoryInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;

use crate::exception::Result;

/// `PropertyNameCollectionFactoryInterface`.
pub trait PropertyNameCollectionFactoryInterface: Send + Sync {
    /// `create($object)`.
    ///
    /// # Errors
    ///
    /// What a cache pool throws.
    fn create(&self, object: &Object) -> Result<Arc<Vec<String>>>;
}
