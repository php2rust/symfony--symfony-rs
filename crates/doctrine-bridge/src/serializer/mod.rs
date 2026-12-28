//! The `Symfony\Bridge\Doctrine\Serializer` namespace (feature
//! `serializer`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_dependency_injection::bundle_support::service::{add_class, string_argument};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_serializer::component_object::ComponentObject;

use self::normalizer::CollectionDenormalizer;

pub mod normalizer;

/// Declares to `registry` the constructor of `CollectionDenormalizer`: the
/// `serializer.denormalizer.doctrine_collection` service, which the
/// container removes where the class is not declared.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = CollectionDenormalizer::CLASS;
    add_class(registry, class, &[], |arguments| {
        let denormalizer = match string_argument(arguments, 0, "collectionClass") {
            Some(collection) => CollectionDenormalizer::with_collection_class(&collection)
                .map_err(|e| {
                    Error::new(
                        ErrorKind::Other(e.class_name()),
                        e.get_message().to_string(),
                    )
                })?,
            None => CollectionDenormalizer::new(),
        };
        Ok(ComponentObject::value(Arc::new(denormalizer)))
    });
}
