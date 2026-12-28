//! PropertyNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/PropertyNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::normalizer::PropertyNormalizerContextBuilder;
use php2rs_rustfony_serializer::normalizer::property_normalizer::{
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
