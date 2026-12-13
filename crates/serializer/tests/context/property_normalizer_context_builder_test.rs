//! PropertyNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/PropertyNormalizerContextBuilderTest.php

use php_value::php_array;
use symfony_serializer::context::ContextBuilderInterface;
use symfony_serializer::context::normalizer::PropertyNormalizerContextBuilder;
use symfony_serializer::normalizer::property_normalizer::{
    NORMALIZE_PROTECTED, NORMALIZE_PUBLIC, NORMALIZE_VISIBILITY,
};

#[test]
fn testWithNormalizeVisibility() {
    let context = PropertyNormalizerContextBuilder::new()
        .with_normalize_visibility(NORMALIZE_PUBLIC | NORMALIZE_PROTECTED)
        .to_array();
    assert_eq!(
        php_array![NORMALIZE_VISIBILITY => NORMALIZE_PUBLIC | NORMALIZE_PROTECTED],
        context
    );
}
