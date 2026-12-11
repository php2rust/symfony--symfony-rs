//! JsonDecodeTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Encoder/JsonDecodeTest.php

use php_value::compare::loose_equals;
use php_value::object::StdClass;
use php_value::{PhpArray, Value};
use symfony_serializer::encoder::{DecoderInterface, JsonDecode, JsonEncoder};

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

/// `testDecodeWithException()` for the provider cases that do not need
/// seld/jsonlint (`json_decode_detailed_errors` off). The jsonlint cases
/// are not ported, so the test stays pending.
#[test]
fn decode_with_exception_without_jsonlint() {
    let cases = [
        ("{'foo': 'bar'}", "Syntax error", PhpArray::new()),
        (
            "kaboom!",
            "Syntax error",
            array(&[("json_decode_detailed_errors", Value::Bool(false))]),
        ),
    ];
    let decode = JsonDecode::default();
    for (value, message, context) in cases {
        let error = decode
            .decode(value.as_bytes(), JsonEncoder::FORMAT, &context)
            .unwrap_err();
        assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\UnexpectedValueException"));
        assert!(error.get_message().contains(message), "{value}");
    }
}
