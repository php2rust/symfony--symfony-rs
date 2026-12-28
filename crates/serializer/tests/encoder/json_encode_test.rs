//! JsonEncodeTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Encoder/JsonEncodeTest.php

use php2rs_compatibility_tools::value::json::JSON_FORCE_OBJECT;
use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_serializer::encoder::{EncoderInterface, JsonEncode, JsonEncoder};

use super::array;

#[test]
fn testSupportsEncoding() {
    let encode = JsonEncode::default();
    assert!(encode.supports_encoding(JsonEncoder::FORMAT, &PhpArray::new()));
    assert!(!encode.supports_encoding("foobar", &PhpArray::new()));
}

#[test]
fn testEncode() {
    // encodeProvider()
    let cases = [
        (Value::Array(PhpArray::new()), "[]", PhpArray::new()),
        (
            Value::Array(PhpArray::new()),
            "{}",
            array(&[("json_encode_options", Value::Int(JSON_FORCE_OBJECT))]),
        ),
        (
            Value::new_object(ArrayObject::new(PhpArray::new())),
            "{}",
            PhpArray::new(),
        ),
        (
            Value::new_object(ArrayObject::new(array(&[("foo", Value::from("bar"))]))),
            "{\"foo\":\"bar\"}",
            PhpArray::new(),
        ),
    ];
    let encode = JsonEncode::default();
    for (to_encode, expected, context) in cases {
        assert_eq!(
            encode
                .encode(&to_encode, JsonEncoder::FORMAT, &context)
                .unwrap()
                .to_string_lossy(),
            expected
        );
    }
}

#[test]
fn testEncodeWithError() {
    let encode = JsonEncode::default();
    let error = encode
        .encode(
            &Value::String(PhpString::from(&b"\xB1\x31"[..])),
            JsonEncoder::FORMAT,
            &PhpArray::new(),
        )
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\UnexpectedValueException"));
}
