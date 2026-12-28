//! JsonDecodeTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Encoder/JsonDecodeTest.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::encoder::{DecoderInterface, JsonDecode, JsonEncoder};
use rstest::rstest;

use super::array;

#[test]
fn testSupportsDecoding() {
    let decode = JsonDecode::default();
    assert!(decode.supports_decoding(JsonEncoder::FORMAT, &PhpArray::new()));
    assert!(!decode.supports_decoding("foobar", &PhpArray::new()));
}

#[test]
fn testDecode() {
    // decodeProvider()
    let foo_bar = array(&[("foo", Value::from("bar"))]);
    let cases = [
        (
            "{\"foo\": \"bar\"}",
            StdClass::object(foo_bar.clone()),
            PhpArray::new(),
        ),
        (
            "{\"foo\": \"bar\"}",
            Value::Array(foo_bar),
            array(&[("json_decode_associative", Value::Bool(true))]),
        ),
    ];
    let decode = JsonDecode::default();
    for (to_decode, expected, context) in cases {
        let decoded = decode
            .decode(to_decode.as_bytes(), JsonEncoder::FORMAT, &context)
            .unwrap();
        assert!(loose_equals(&expected, &decoded), "{to_decode}");
    }
}

/// `testDecodeWithException()`: the cases with
/// `json_decode_detailed_errors` need seld/jsonlint (feature `jsonlint`).
#[rstest]
#[case::single_quotes("{'foo': 'bar'}", "Syntax error", PhpArray::new())]
#[cfg_attr(
    feature = "jsonlint",
    case::single_quotes_detailed(
        "{'foo': 'bar'}",
        "single quotes instead of double quotes",
        array(&[("json_decode_detailed_errors", Value::Bool(true))]),
    )
)]
#[case::kaboom(
    "kaboom!",
    "Syntax error",
    array(&[("json_decode_detailed_errors", Value::Bool(false))]),
)]
#[cfg_attr(
    feature = "jsonlint",
    case::kaboom_detailed(
        "kaboom!",
        "Expected one of: 'STRING', 'NUMBER', 'NULL',",
        array(&[("json_decode_detailed_errors", Value::Bool(true))]),
    )
)]
fn testDecodeWithException(#[case] value: &str, #[case] message: &str, #[case] context: PhpArray) {
    let error = JsonDecode::default()
        .decode(value.as_bytes(), JsonEncoder::FORMAT, &context)
        .unwrap_err();
    assert!(
        error.is_a("Symfony\\Component\\Serializer\\Exception\\UnexpectedValueException")
            && error.get_message().contains(message),
        "{}",
        error.get_message()
    );
}
