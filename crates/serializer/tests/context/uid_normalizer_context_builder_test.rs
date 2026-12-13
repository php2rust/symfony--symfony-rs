//! UidNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/UidNormalizerContextBuilderTest.php

use php_value::{Value, php_array};
use rstest::rstest;
use symfony_serializer::context::ContextBuilderInterface;
use symfony_serializer::context::normalizer::UidNormalizerContextBuilder;
use symfony_serializer::normalizer::uid_normalizer::{
    NORMALIZATION_FORMAT_BASE32, NORMALIZATION_FORMAT_KEY,
};

use crate::normalizer::support::expect_error;

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(Some(NORMALIZATION_FORMAT_BASE32))]
#[case::with_null_values(None)]
fn testWithers(#[case] format: Option<&str>) {
    let context = UidNormalizerContextBuilder::new()
        .with_normalization_format(format)
        .unwrap()
        .to_array();
    assert_eq!(
        php_array![NORMALIZATION_FORMAT_KEY => format.map_or(Value::Null, Value::from)],
        context
    );
}

#[test]
fn testCannotSetInvalidUidNormalizationFormat() {
    expect_error(
        UidNormalizerContextBuilder::new().with_normalization_format(Some("invalid format")),
        "InvalidArgumentException",
        None,
    );
}
