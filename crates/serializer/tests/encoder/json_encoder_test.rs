//! JsonEncoderTest.php at symfony/serializer.
//!
//! `setUp()` builds the serializer with a `CustomNormalizer`; it is not
//! ported, and the tests serialize only arrays and floats, which the
//! serializer normalizes itself, so the serializer here has no normalizer.
//! PHP's `json_last_error()` has no counterpart: those asserts are left out.
//!
//! Upstream: symfony/serializer Tests/Encoder/JsonEncoderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::json::{
    JSON_NUMERIC_CHECK, JSON_PARTIAL_OUTPUT_ON_ERROR, JSON_UNESCAPED_UNICODE,
};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_serializer::encoder::{DecoderInterface, EncoderInterface, JsonEncoder};
use php2rs_rustfony_serializer::serializer::Serializer;
use php2rs_rustfony_serializer::{Component, SerializerInterface};

use super::array;

fn serializer() -> Arc<Serializer> {
    Serializer::new(
        Vec::new(),
        vec![Arc::new(JsonEncoder::default()) as Component],
        PhpArray::new(),
    )
    .unwrap()
}

fn encode(encoder: &JsonEncoder, data: &Value, context: &PhpArray) -> String {
    encoder
        .encode(data, "json", context)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// `getJsonSource()`.
const JSON_SOURCE: &str = r#"{"foo":"foo","bar":["a","b"],"baz":{"key":"val","key2":"val","A B":"bar","item":[{"title":"title1"},{"title":"title2"}],"Barry":{"FooBar":{"Baz":"Ed","@id":1}}},"qux":"1"}"#;

/// `getObject()`.
fn get_object() -> Value {
    let list = |items: Vec<Value>| Value::Array(PhpArray::list(items));
    StdClass::object(array(&[
        ("foo", Value::from("foo")),
        ("bar", list(vec![Value::from("a"), Value::from("b")])),
        (
            "baz",
            Value::Array(array(&[
                ("key", Value::from("val")),
                ("key2", Value::from("val")),
                ("A B", Value::from("bar")),
                (
                    "item",
                    list(vec![
                        Value::Array(array(&[("title", Value::from("title1"))])),
                        Value::Array(array(&[("title", Value::from("title2"))])),
                    ]),
                ),
                (
                    "Barry",
                    Value::Array(array(&[(
                        "FooBar",
                        Value::Array(array(&[("Baz", Value::from("Ed")), ("@id", Value::Int(1))])),
                    )])),
                ),
            ])),
        ),
        ("qux", Value::from("1")),
    ]))
}

#[test]
fn testEncodeScalar() {
    let obj = StdClass::object(array(&[("foo", Value::from("foo"))]));
    assert_eq!(
        encode(&JsonEncoder::default(), &obj, &PhpArray::new()),
        r#"{"foo":"foo"}"#
    );
}

#[test]
fn testComplexObject() {
    assert_eq!(
        encode(&JsonEncoder::default(), &get_object(), &PhpArray::new()),
        JSON_SOURCE
    );
}

#[test]
fn testOptions() {
    let serializer = serializer();
    let context = array(&[("json_encode_options", Value::Int(JSON_NUMERIC_CHECK))]);
    let arr = Value::Array(array(&[("foo", Value::from("3"))]));

    assert_eq!(
        serializer
            .serialize(&arr, "json", &context)
            .unwrap()
            .to_string_lossy(),
        r#"{"foo":3}"#
    );
    assert_eq!(
        serializer
            .serialize(&arr, "json", &PhpArray::new())
            .unwrap()
            .to_string_lossy(),
        r#"{"foo":"3"}"#,
        "Context should not be persistent"
    );
}

#[test]
fn testWithDefaultContext() {
    let default_context = array(&[
        ("json_encode_options", Value::Int(JSON_UNESCAPED_UNICODE)),
        ("json_decode_associative", Value::Bool(false)),
    ]);
    let encoder = JsonEncoder::new(None, None, &default_context);
    let data = StdClass::object(array(&[("msg", Value::from("你好"))]));

    let json = encode(&encoder, &data, &PhpArray::new());
    assert_eq!(json, r#"{"msg":"你好"}"#);
    let decoded = encoder
        .decode(json.as_bytes(), "json", &PhpArray::new())
        .unwrap();
    assert!(loose_equals(&data, &decoded));
}

fn not_utf8() -> Value {
    Value::Array(array(&[
        ("utf8", Value::from("Hello World!")),
        (
            "notUtf8",
            Value::String(PhpString::from(&b"\xb0\xd0\xb5\xd0"[..])),
        ),
    ]))
}

#[test]
fn testEncodeNotUtf8WithoutPartialOnError() {
    let error = JsonEncoder::default()
        .encode(&not_utf8(), "json", &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\UnexpectedValueException"));
}

#[test]
fn testEncodeNotUtf8WithPartialOnError() {
    let context = array(&[(
        "json_encode_options",
        Value::Int(JSON_PARTIAL_OUTPUT_ON_ERROR),
    )]);
    assert_eq!(
        encode(&JsonEncoder::default(), &not_utf8(), &context),
        r#"{"utf8":"Hello World!","notUtf8":null}"#
    );
    assert_eq!(
        serializer()
            .serialize(&Value::Float(f64::NAN), "json", &context)
            .unwrap()
            .to_string_lossy(),
        "0"
    );
}

#[test]
fn testDecodeFalseString() {
    let result = JsonEncoder::default()
        .decode(b"false", "json", &PhpArray::new())
        .unwrap();
    assert_eq!(result, Value::Bool(false));
}
