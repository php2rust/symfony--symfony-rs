//! BackedEnumNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/BackedEnumNormalizerContextBuilderTest.php

use php_value::php_array;
use symfony_serializer::context::ContextBuilderInterface;
use symfony_serializer::context::normalizer::BackedEnumNormalizerContextBuilder;
use symfony_serializer::normalizer::backed_enum_normalizer::ALLOW_INVALID_VALUES;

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
