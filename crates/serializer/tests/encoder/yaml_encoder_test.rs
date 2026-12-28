//! YamlEncoderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Encoder/YamlEncoderTest.php

use php2rs_compatibility_tools::value::object::{ArrayObject, StdClass};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::encoder::yaml_encoder::{
    YAML_FLAGS, YAML_INDENT, YAML_INDENTATION, YAML_INLINE, YamlEncoder,
};
use php2rs_rustfony_serializer::encoder::{DecoderInterface, EncoderInterface};
use php2rs_rustfony_serializer::exception::Class;
use symfony_yaml::Flags;

fn encoder() -> YamlEncoder {
    YamlEncoder::new(&PhpArray::new()).unwrap()
}

fn encode(encoder: &YamlEncoder, data: &Value, context: &PhpArray) -> String {
    encoder
        .encode(data, "yaml", context)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn array_object() -> Value {
    Value::new_object(ArrayObject::new(php_array!["foo" => 1]))
}

#[test]
fn testEncode() {
    let encoder = encoder();

    assert_eq!(
        encode(&encoder, &Value::from("foo"), &PhpArray::new()),
        "foo"
    );
    assert_eq!(
        encode(
            &encoder,
            &Value::Array(php_array!["foo" => 1]),
            &PhpArray::new()
        ),
        "{ foo: 1 }"
    );
    assert_eq!(encode(&encoder, &array_object(), &PhpArray::new()), "null");
    assert_eq!(
        encode(
            &encoder,
            &array_object(),
            &php_array!["preserve_empty_objects" => true]
        ),
        "{ foo: 1 }"
    );
}

#[test]
fn testSupportsEncoding() {
    let encoder = encoder();

    assert!(encoder.supports_encoding("yaml", &PhpArray::new()));
    assert!(encoder.supports_encoding("yml", &PhpArray::new()));
    assert!(!encoder.supports_encoding("json", &PhpArray::new()));
}

#[test]
fn testDecode() {
    let encoder = encoder();

    assert_eq!(
        encoder.decode(b"foo", "yaml", &PhpArray::new()).unwrap(),
        Value::from("foo")
    );
    assert_eq!(
        encoder
            .decode(b"{ foo: 1 }", "yaml", &PhpArray::new())
            .unwrap(),
        Value::Array(php_array!["foo" => 1])
    );
}

#[test]
fn testSupportsDecoding() {
    let encoder = encoder();

    assert!(encoder.supports_decoding("yaml", &PhpArray::new()));
    assert!(encoder.supports_decoding("yml", &PhpArray::new()));
    assert!(!encoder.supports_decoding("json", &PhpArray::new()));
}

#[test]
fn testIndentation() {
    let encoder = YamlEncoder::new(&php_array![YAML_INLINE => 100, YAML_INDENTATION => 7]).unwrap();

    let expected = "foo:\n       bar: baz\n";
    assert_eq!(
        encode(
            &encoder,
            &Value::Array(php_array!["foo" => php_array!["bar" => "baz"]]),
            &PhpArray::new()
        ),
        expected
    );
}

#[test]
fn testContext() {
    let flags = i64::from(Flags::DUMP_OBJECT.0 | Flags::PARSE_OBJECT.0);
    let encoder =
        YamlEncoder::new(&php_array![YAML_INLINE => 1, YAML_INDENT => 4, YAML_FLAGS => flags])
            .unwrap();

    let object = StdClass::object(php_array!["bar" => 2]);

    let legacy_tag = "    foo: !php/object:O:8:\"stdClass\":1:{s:3:\"bar\";i:2;}\n";
    let spaced_tag = "    foo: !php/object 'O:8:\"stdClass\":1:{s:3:\"bar\";i:2;}'\n";
    let dumped = encode(
        &encoder,
        &Value::Array(php_array!["foo" => object.clone()]),
        &PhpArray::new(),
    );
    assert!(dumped == legacy_tag || dumped == spaced_tag, "{dumped}");
    assert_eq!(
        encode(
            &encoder,
            &Value::Array(php_array!["foo" => object]),
            &php_array![YAML_INLINE => 0, YAML_INDENT => 2, YAML_FLAGS => 0]
        ),
        "  { foo: null }"
    );
    let decoded = encoder
        .decode(
            b"foo: !php/object 'O:8:\"stdClass\":1:{s:3:\"bar\";i:2;}'",
            "yaml",
            &PhpArray::new(),
        )
        .unwrap();
    // assertEquals: an equal stdClass.
    let foo = decoded.as_array().unwrap().get(&"foo".into()).unwrap();
    let foo = foo.as_object().unwrap();
    assert_eq!(foo.class(), "stdClass");
    assert_eq!(foo.properties(), php_array!["bar" => 2]);
    assert_eq!(
        encoder
            .decode(
                b"foo: !php/object 'O:8:\"stdClass\":1:{s:3:\"bar\";i:2;}'",
                "yaml",
                &php_array![YAML_FLAGS => 0]
            )
            .unwrap(),
        Value::Array(php_array!["foo" => Value::Null])
    );
}

#[test]
fn testInvalidYaml() {
    let encoder = encoder();

    let error = encoder.decode(b"\t", "yaml", &PhpArray::new()).unwrap_err();
    assert_eq!(error.class, Class::NotEncodableValue);
}
