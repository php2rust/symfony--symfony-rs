//! DateIntervalNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/DateIntervalNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::normalizer::DateIntervalNormalizerContextBuilder;
use php2rs_rustfony_serializer::normalizer::date_interval_normalizer::FORMAT_KEY;
use rstest::rstest;

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(Some("format"))]
#[case::with_null_values(None)]
fn testWithers(#[case] format: Option<&str>) {
    let context = DateIntervalNormalizerContextBuilder::new()
        .with_format(format)
        .to_array();
    assert_eq!(
        php_array![FORMAT_KEY => format.map_or(Value::Null, Value::from)],
        context
    );
}
