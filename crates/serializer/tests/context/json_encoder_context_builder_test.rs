//! JsonEncoderContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Encoder/JsonEncoderContextBuilderTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::encoder::JsonEncoderContextBuilder;
use php2rs_rustfony_serializer::encoder::{JsonDecode, JsonEncode};
use rstest::rstest;

/// `\JSON_PRETTY_PRINT`.
const JSON_PRETTY_PRINT: i64 = 128;
/// `\JSON_BIGINT_AS_STRING`.
const JSON_BIGINT_AS_STRING: i64 = 2;

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(
    Some(JSON_PRETTY_PRINT),
    Some(JSON_BIGINT_AS_STRING),
    Some(true),
    Some(1024)
)]
#[case::with_null_values(None, None, None, None)]
fn testWithers(
    #[case] encode_options: Option<i64>,
    #[case] decode_options: Option<i64>,
    #[case] associative: Option<bool>,
    #[case] recursion_depth: Option<i64>,
) {
    let int = |v: Option<i64>| v.map_or(Value::Null, Value::Int);
    let values = php_array![
        JsonEncode::OPTIONS => int(encode_options),
        JsonDecode::OPTIONS => int(decode_options),
        JsonDecode::ASSOCIATIVE => associative.map_or(Value::Null, Value::Bool),
        JsonDecode::RECURSION_DEPTH => int(recursion_depth),
    ];
    let context = JsonEncoderContextBuilder::new()
        .with_encode_options(encode_options)
        .with_decode_options(decode_options)
        .with_associative(associative)
        .with_recursion_depth(recursion_depth)
        .to_array();
    assert_eq!(values, context);
}
