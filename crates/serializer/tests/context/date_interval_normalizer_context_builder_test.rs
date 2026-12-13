//! DateIntervalNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/DateIntervalNormalizerContextBuilderTest.php

use php_value::{Value, php_array};
use rstest::rstest;
use symfony_serializer::context::ContextBuilderInterface;
use symfony_serializer::context::normalizer::DateIntervalNormalizerContextBuilder;
use symfony_serializer::normalizer::date_interval_normalizer::FORMAT_KEY;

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
