//! UnwrappingDenormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/UnwrappingDenormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::normalizer::UnwrappingDenormalizerContextBuilder;
use php2rs_rustfony_serializer::normalizer::unwrapping_denormalizer::UNWRAP_PATH;
use rstest::rstest;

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
