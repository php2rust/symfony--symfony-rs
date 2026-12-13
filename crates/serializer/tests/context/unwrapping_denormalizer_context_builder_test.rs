//! UnwrappingDenormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/UnwrappingDenormalizerContextBuilderTest.php

use php_value::{Value, php_array};
use rstest::rstest;
use symfony_serializer::context::ContextBuilderInterface;
use symfony_serializer::context::normalizer::UnwrappingDenormalizerContextBuilder;
use symfony_serializer::normalizer::unwrapping_denormalizer::UNWRAP_PATH;

use crate::normalizer::support::expect_error;

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(Some("foo"))]
#[case::with_null_values(None)]
fn testWithers(#[case] path: Option<&str>) {
    let context = UnwrappingDenormalizerContextBuilder::new()
        .with_unwrap_path(path)
        .unwrap()
        .to_array();
    assert_eq!(
        php_array![UNWRAP_PATH => path.map_or(Value::Null, Value::from)],
        context
    );
}

#[test]
fn testCannotSetInvalidPropertyPath() {
    expect_error(
        UnwrappingDenormalizerContextBuilder::new().with_unwrap_path(Some("invalid path...")),
        "InvalidArgumentException",
        None,
    );
}
