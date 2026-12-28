//! CacheableObjectAttributesTestTrait.php: one normalizer normalizes
//! objects of one class with and without uninitialized properties.
//!
//! Upstream: symfony/serializer Tests/Normalizer/Features/CacheableObjectAttributesTestTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::Component;

use crate::normalizer::support::{ctx, normalize};

/// `assertCollectionNormalizedProperly()`.
fn assert_collection_normalized_properly(
    normalizer: &Component,
    collection: &[Value],
    expected: &[PhpArray],
) {
    assert_eq!(expected.len(), collection.len());
    for (object, expected) in collection.iter().zip(expected) {
        let result = normalize(normalizer, object, None, &ctx()).unwrap();
        // assertSame: same pairs in the same order.
        assert_eq!(&Value::Array(expected.clone()), &result);
    }
}

pub fn test_object_collection_normalization(
    normalizer: &Component,
    (collection, expected): (Vec<Value>, Vec<PhpArray>),
) {
    assert_collection_normalized_properly(normalizer, &collection, &expected);
}

pub fn test_reversed_object_collection_normalization(
    normalizer: &Component,
    (mut collection, mut expected): (Vec<Value>, Vec<PhpArray>),
) {
    collection.reverse();
    expected.reverse();
    assert_collection_normalized_properly(normalizer, &collection, &expected);
}
