//! SerializerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/SerializerContextBuilderTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::context::{ContextBuilderInterface, SerializerContextBuilder};
use php2rs_rustfony_serializer::normalizer::{
    COLLECT_DENORMALIZATION_ERRORS, COLLECT_EXTRA_ATTRIBUTES_ERRORS,
};
use php2rs_rustfony_serializer::serializer::EMPTY_ARRAY_AS_OBJECT;
use rstest::rstest;

/// `withersDataProvider()`: `With values` and `With null values`.
#[rstest]
#[case::with_values(Some(true), Some(false), Some(false))]
#[case::with_null_values(None, None, None)]
fn testWithers(
    #[case] empty_array_as_object: Option<bool>,
    #[case] collect_denormalization_errors: Option<bool>,
    #[case] collect_extra_attributes_errors: Option<bool>,
) {
    let nullable = |v: Option<bool>| v.map_or(Value::Null, Value::Bool);
    let values = php_array![
        EMPTY_ARRAY_AS_OBJECT => nullable(empty_array_as_object),
        COLLECT_DENORMALIZATION_ERRORS => nullable(collect_denormalization_errors),
        COLLECT_EXTRA_ATTRIBUTES_ERRORS => nullable(collect_extra_attributes_errors),
    ];
    let context = SerializerContextBuilder::new()
        .with_empty_array_as_object(empty_array_as_object)
        .with_collect_denormalization_errors(collect_denormalization_errors)
        .with_collect_extra_attributes_errors(collect_extra_attributes_errors)
        .to_array();
    assert_eq!(values, context);
}
