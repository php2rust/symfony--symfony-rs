//! UidNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/UidNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::normalizer::UidNormalizerContextBuilder;
use php2rs_rustfony_serializer::normalizer::uid_normalizer::{
    NORMALIZATION_FORMAT_BASE32, NORMALIZATION_FORMAT_KEY,
};
use rstest::rstest;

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
