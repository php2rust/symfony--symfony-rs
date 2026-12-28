//! BackedEnumNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/BackedEnumNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::normalizer::BackedEnumNormalizerContextBuilder;
use php2rs_rustfony_serializer::normalizer::backed_enum_normalizer::ALLOW_INVALID_VALUES;

#[test]
fn testWithers() {
    let context = BackedEnumNormalizerContextBuilder::new()
        .with_allow_invalid_values(true)
        .to_array();
    assert_eq!(php_array![ALLOW_INVALID_VALUES => true], context);

    let context = BackedEnumNormalizerContextBuilder::new()
        .with_allow_invalid_values(false)
        .to_array();
    assert_eq!(php_array![ALLOW_INVALID_VALUES => false], context);
}
