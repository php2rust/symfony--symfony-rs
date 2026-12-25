//! Port of symfony/json-streamer Tests/JsonStreamReaderTest.php.
//!
//! Each test reads with a directory of its own (upstream's tests share one
//! and run one at a time). `assertRead()` reads the JSON as a string and
//! from a `php://temp` stream, as upstream does; an object read from a
//! stream is a lazy ghost, initialized when a property is first read.
//!
//! Upstream: symfony/json-streamer Tests/JsonStreamReaderTest.php

use std::sync::Arc;

use php_value::date_interval::DateInterval;
use php_value::reflection::engine;
use php_value::{Key, Object, PhpArray, Value};
use rstest::rstest;
use symfony_json_streamer::exception::Previous;
use symfony_json_streamer::json_stream_reader::Input;
use symfony_json_streamer::stream::Stream;
use symfony_json_streamer::transformers::{Transformer, TransformerMap};
use symfony_json_streamer::{Error, JsonStreamReader, Result};
use symfony_type_info::{IsList, Type};

use crate::declared::{assert_equals, declare, enum_case, fixture, get, model, new};
use crate::fixtures::{
    DivideStringAndCastToIntValueTransformer, HeightValueObjectTransformer,
    StringToBooleanValueTransformer, SyntheticPropertyMetadataLoader, property, transformer_class,
    value_object,
};
use crate::json_stream_writer_test::{
    EXCEPTION_INTERFACE, array, key, unresolvable_message, values,
};
use crate::support::{assert_date_equals, date, options, zone};
use crate::write::stream_writer_generator_test::{
    backed_enum, dict, int_keyed, list, nullable, object,
};

const UNEXPECTED_VALUE: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException";
const INVALID_STREAM: &str = "Symfony\\Component\\JsonStreamer\\Exception\\InvalidStreamException";

/// `sys_get_temp_dir().'/symfony_json_streamer_test/stream_reader'`, one
/// per test, emptied.
fn stream_readers_dir(case: &str) -> String {
    let dir = std::env::temp_dir()
        .join("symfony_json_streamer_test")
        .join("json_stream_reader")
        .join(case);
    let _ = std::fs::remove_dir_all(&dir);
    dir.to_string_lossy().into_owned()
}

fn reader(case: &str, transformers: Vec<(String, Transformer)>) -> JsonStreamReader {
    declare();
    let dir = stream_readers_dir(case);
    JsonStreamReader::create(transformers, Some(dir.as_bytes()))
}

/// `fopen('php://temp', 'w')`, the JSON written, rewound.
fn temp_stream(json: &str) -> Stream {
    let stream = Stream::temp();
    stream.write(json.as_bytes());
    stream.rewind();
    stream
}

fn s(text: &str) -> Value {
    Value::string(text)
}

/// `$reader->read($json, ...)` and `$reader->read($resource, ...)`.
fn read_both(reader: &JsonStreamReader, json: &str, ty: &Type, options: &PhpArray) -> [Value; 2] {
    let stream = temp_stream(json);
    [
        reader
            .read(Input::String(json.as_bytes()), ty, options)
            .unwrap_or_else(|e| panic!("read string {json}: {e}")),
        reader
            .read(Input::Stream(&stream), ty, options)
            .unwrap_or_else(|e| panic!("read stream {json}: {e}")),
    ]
}

/// `assertRead($reader, $read, $json, $type)` with an expected value.
#[track_caller]
fn assert_read(reader: &JsonStreamReader, expected: &Value, json: &str, ty: &Type) {
    for read in read_both(reader, json, ty, &PhpArray::new()) {
        assert_equals(expected, &read);
    }
}

/// `assertRead($reader, $assert, $json, $type, $options)` with a callable.
#[track_caller]
fn assert_read_with(
    reader: &JsonStreamReader,
    assert: impl Fn(&Value),
    json: &str,
    ty: &Type,
    options: &PhpArray,
) {
    for read in read_both(reader, json, ty, options) {
        assert(&read);
    }
}

fn obj(value: &Value) -> &Object {
    match value {
        Value::Object(object) => object,
        other => panic!("an object: {other:?}"),
    }
}

/// `$value->$name`, the lazy ghost initialized first.
#[track_caller]
fn prop(value: &Value, name: &str) -> Value {
    get(obj(value), name)
}

/// `$value->$name`, its exception as this crate's error.
fn try_prop(value: &Value, name: &str) -> Result<Value> {
    engine::read_property(obj(value), name).map_err(Error::from_thrown)
}

/// `$value[$key]`.
#[track_caller]
fn at(value: &Value, index: impl Into<Key>) -> Value {
    let Value::Array(array) = value else {
        panic!("an array: {value:?}");
    };
    let index = index.into();
    array
        .get(&index)
        .cloned()
        .unwrap_or_else(|| panic!("no key {index:?} in {value:?}"))
}

/// `iterator_to_array($value)` (an array stays as it is).
fn iterator_to_array(value: &Value) -> Value {
    match value {
        Value::Array(_) => value.clone(),
        Value::Object(object) => {
            let entries = object
                .traverse()
                .expect("a Traversable")
                .expect("traversed");
            let mut array = PhpArray::new();
            for (k, v) in entries {
                let k = match k {
                    Value::Int(i) => Key::Int(i),
                    Value::String(s) => Key::from(s),
                    other => panic!("a key: {other:?}"),
                };
                array.insert(k, v);
            }
            Value::Array(array)
        }
        other => panic!("iterable: {other:?}"),
    }
}

#[track_caller]
fn assert_instance_of(class: &str, value: &Value) {
    assert_eq!(class, obj(value).class(), "{value:?}");
}

fn dummy_backed_enum(case: &str) -> Value {
    enum_case(&fixture("Enum\\DummyBackedEnum"), case)
}

fn bools() -> Value {
    values(vec![Value::Bool(true), Value::Bool(false)])
}

#[test]
fn testReadScalar() {
    let reader = reader("scalar", Vec::new());
    assert_read(&reader, &Value::Null, "null", &nullable(Type::int()));
    assert_read(&reader, &Value::Bool(true), "true", &Type::bool());
    let foo_bar = values(vec![
        array(vec![("foo", Value::Int(1)), ("bar", Value::Int(2))]),
        array(vec![("foo", Value::Int(3))]),
    ]);
    assert_read(
        &reader,
        &foo_bar,
        "[{\"foo\": 1, \"bar\": 2}, {\"foo\": 3}]",
        &Type::builtin(symfony_type_info::TypeIdentifier::Array),
    );
    assert_read(
        &reader,
        &foo_bar,
        "[{\"foo\": 1, \"bar\": 2}, {\"foo\": 3}]",
        &Type::builtin(symfony_type_info::TypeIdentifier::Iterable),
    );
    let mut foo = PhpArray::new();
    foo.insert("foo", s("bar"));
    assert_read(
        &reader,
        &php_value::object::StdClass::object(foo),
        "{\"foo\": \"bar\"}",
        &Type::object(),
    );
    assert_read(
        &reader,
        &dummy_backed_enum("ONE"),
        "1",
        &backed_enum(Some(Type::string())),
    );
}

#[test]
fn testRejectsUnknownPropertyWithInvalidUnicodeEscapeFromStream() {
    let reader = reader("invalid_unicode_escape", Vec::new());
    let stream = temp_stream("{\"id\":1,\"extra\":\"\\uD800\"}");
    let read = reader
        .read(
            Input::Stream(&stream),
            &object("ClassicDummy"),
            &PhpArray::new(),
        )
        .unwrap();
    let error = try_prop(&read, "id").unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
}

#[test]
fn testReadCollection() {
    let reader = reader("collection", Vec::new());
    let array_of_bools = Type::array(Some(Type::bool()), None, IsList::No).unwrap();
    assert_read(
        &reader,
        &bools(),
        "{\"0\": true, \"1\": false}",
        &array_of_bools,
    );
    assert_read(&reader, &bools(), "[true, false]", &array_of_bools);
    assert_read_with(
        &reader,
        |read| {
            assert_eq!(Value::Int(1), prop(&at(read, 0), "id"));
            assert_eq!(Value::Int(2), prop(&at(read, 1), "id"));
        },
        "[{\"id\":1,\"name\":\"a\"},{\"id\":2,\"name\":\"b\"}]",
        &Type::array(Some(object("ClassicDummy")), None, IsList::No).unwrap(),
        &PhpArray::new(),
    );
    assert_read(&reader, &bools(), "[true, false]", &list(Type::bool()));
    let iterable = |key: Option<Type>| Type::iterable(Some(Type::bool()), key).unwrap();
    for (json, ty) in [
        ("{\"0\": true, \"1\": false}", iterable(None)),
        ("[true, false]", iterable(None)),
        ("[true, false]", iterable(Some(Type::int()))),
    ] {
        assert_read_with(
            &reader,
            |read| assert_equals(&bools(), &iterator_to_array(read)),
            json,
            &ty,
            &PhpArray::new(),
        );
    }
    assert_read_with(
        &reader,
        |read| {
            // a `\Generator` from a string and from a stream
            assert!(matches!(read, Value::Object(_)), "{read:?}");
            assert_equals(&bools(), &iterator_to_array(read));
        },
        "[true, false]",
        &Type::collection(
            Type::object_of("Traversable"),
            Some(Type::bool()),
            Some(Type::int()),
            IsList::No,
        )
        .unwrap(),
        &PhpArray::new(),
    );
    let three_seven = array(vec![("3", Value::Bool(true)), ("7", Value::Bool(false))]);
    let json = "{\"3\": true, \"7\": false}";
    let int_bools = int_keyed(Type::bool());
    assert_read(&reader, &three_seven, json, &int_bools);
    assert_read(&reader, &bools(), "[true, false]", &int_bools);
    assert_read_with(
        &reader,
        |read| assert_equals(&three_seven, &iterator_to_array(read)),
        json,
        &iterable(Some(Type::int())),
        &PhpArray::new(),
    );
    assert_read(
        &reader,
        &array(vec![
            ("5", values(vec![s("a"), s("b")])),
            ("9", array(vec![("3", s("c"))])),
        ]),
        "{\"5\": [\"a\", \"b\"], \"9\": {\"3\": \"c\"}}",
        &int_keyed(int_keyed(Type::string())),
    );
}

#[test]
fn testReadArrayShapeWithQuotedKey() {
    let reader = reader("array_shape_quoted_key", Vec::new());
    let ty = Type::array_shape(
        vec![
            (Key::from("it's"), Type::int().into()),
            (Key::from("a\\'b"), Type::int().into()),
        ],
        true,
        None,
        None,
    )
    .unwrap();
    assert_read(
        &reader,
        &array(vec![("it's", Value::Int(1)), ("a\\'b", Value::Int(2))]),
        "{\"it's\": 1, \"a\\\\'b\": 2}",
        &ty,
    );
}

#[test]
fn testReadObjectWithQuotedStreamedNameAndValueTransformerId() {
    let reader = reader(
        "quoted_streamed_name",
        vec![(
            "divide'it".to_owned(),
            property(DivideStringAndCastToIntValueTransformer),
        )],
    );
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithQuotes"), read);
            assert_eq!(Value::Int(5), prop(read, "name"));
            assert_eq!(Value::Int(10), prop(read, "transformed"));
        },
        "{\"it's \\\\' quoted\": 5, \"transformed\": \"20\"}",
        &object("DummyWithQuotes"),
        &options(&[("scale", Value::Int(1))]),
    );
}

#[test]
fn testReadTypeWithUnsupportedCharacters() {
    let reader = reader("unsupported_characters", Vec::new());
    let ty = Type::array_shape(
        vec![(Key::from("foo*/bar"), Type::int().into())],
        true,
        None,
        None,
    )
    .unwrap();
    assert_read(
        &reader,
        &array(vec![("foo*/bar", Value::Int(1))]),
        "{\"foo*/bar\": 1}",
        &ty,
    );
}

#[test]
fn testReadObject() {
    let reader = reader("object", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("ClassicDummy"), read);
            assert_eq!(Value::Int(10), prop(read, "id"));
            assert_eq!(s("dummy name"), prop(read, "name"));
        },
        "{\"id\": 10, \"name\": \"dummy name\"}",
        &object("ClassicDummy"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithGenerics() {
    let reader = reader("generics", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithGenerics"), read);
            let dummy = at(&prop(read, "dummies"), 0);
            assert_eq!(Value::Int(10), prop(&dummy, "id"));
            assert_eq!(s("dummy name"), prop(&dummy, "name"));
        },
        "{\"dummies\":[{\"id\":10,\"name\":\"dummy name\"}]}",
        &Type::generic(object("DummyWithGenerics"), vec![object("ClassicDummy")]).unwrap(),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithConcreteInheritedGenerics() {
    let reader = reader("concrete_inherited_generics", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithConcreteInheritedGenerics"), read);
            assert_eq!(Value::Int(1), prop(read, "extra"));
            let dummy = at(&prop(read, "dummies"), 0);
            assert_instance_of(&model("ClassicDummy"), &dummy);
            assert_eq!(Value::Int(10), prop(&dummy, "id"));
            assert_eq!(s("dummy name"), prop(&dummy, "name"));
        },
        "{\"extra\":1,\"dummies\":[{\"id\":10,\"name\":\"dummy name\"}]}",
        &object("DummyWithConcreteInheritedGenerics"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithNestedGenerics() {
    let reader = reader("nested_generics", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithNestedGenerics"), read);
            let first = |value: &Value| at(&prop(value, "dummies"), 0);
            let dummy = first(&prop(read, "dummies"));
            assert_instance_of(&model("ClassicDummy"), &dummy);
            assert_eq!(Value::Int(1), prop(&dummy, "id"));
            let dummy = first(&at(&prop(read, "dummiesList"), 0));
            assert_instance_of(&model("ClassicDummy"), &dummy);
            assert_eq!(Value::Int(2), prop(&dummy, "id"));
            let dummy = first(&prop(read, "nullableDummies"));
            assert_instance_of(&model("ClassicDummy"), &dummy);
            assert_eq!(Value::Int(3), prop(&dummy, "id"));
            let nested = first(&prop(read, "nestedDummies"));
            assert_instance_of(&model("DummyWithGenerics"), &nested);
            let dummy = first(&nested);
            assert_instance_of(&model("ClassicDummy"), &dummy);
            assert_eq!(Value::Int(4), prop(&dummy, "id"));
            let dummy = first(&prop(read, "namedDummies"));
            assert_instance_of(&model("DummyWithNameAttributes"), &dummy);
            assert_eq!(Value::Int(5), prop(&dummy, "id"));
        },
        "{\"dummies\":{\"dummies\":[{\"id\":1}]},\"dummiesList\":[{\"dummies\":[{\"id\":2}]}],\"nullableDummies\":{\"dummies\":[{\"id\":3}]},\"nestedDummies\":{\"dummies\":[{\"dummies\":[{\"id\":4}]}]},\"namedDummies\":{\"dummies\":[{\"@id\":5}]}}",
        &object("DummyWithNestedGenerics"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithStreamedName() {
    let reader = reader("streamed_name", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithNameAttributes"), read);
            assert_eq!(Value::Int(10), prop(read, "id"));
        },
        "{\"@id\": 10}",
        &object("DummyWithNameAttributes"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithNumericStreamedNames() {
    let reader = reader("numeric_streamed_names", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithNumericStreamedNames"), read);
            assert_eq!(
                [Value::Int(10), Value::Int(20), s("twelve")],
                [
                    prop(read, "first"),
                    prop(read, "second"),
                    prop(read, "third")
                ]
            );
        },
        "{\"0\": 10, \"1\": 20, \"12\": \"twelve\"}",
        &object("DummyWithNumericStreamedNames"),
        &PhpArray::new(),
    );
}

fn value_transformers() -> Vec<(String, Transformer)> {
    vec![
        (
            transformer_class("StringToBooleanValueTransformer"),
            property(StringToBooleanValueTransformer),
        ),
        (
            transformer_class("DivideStringAndCastToIntValueTransformer"),
            property(DivideStringAndCastToIntValueTransformer),
        ),
    ]
}

#[test]
fn testReadObjectWithValueTransformer() {
    let reader = reader("value_transformer", value_transformers());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithValueTransformerAttributes"), read);
            assert_eq!(Value::Int(10), prop(read, "id"));
            assert_eq!(Value::Bool(true), prop(read, "active"));
            assert_eq!(s("LOWERCASE NAME"), prop(read, "name"));
            assert_eq!(
                values(vec![Value::Int(0), Value::Int(1)]),
                prop(read, "range")
            );
        },
        "{\"id\": \"20\", \"active\": \"true\", \"name\": \"lowercase name\", \"range\": \"0..1\"}",
        &object("DummyWithValueTransformerAttributes"),
        &options(&[("scale", Value::Int(1))]),
    );
}

fn height(value: i64, unit: &str) -> Value {
    Value::Object(new(
        &fixture("ValueObject\\Height"),
        &[Value::Int(value), s(unit)],
    ))
}

#[test]
fn testReadObjectWithValueObjects() {
    let reader = reader(
        "value_objects",
        vec![(
            fixture("ValueObject\\Height"),
            value_object(HeightValueObjectTransformer),
        )],
    );
    let ty = object("DummyWithValueObjects");
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithValueObjects"), read);
            assert_equals(&height(10, "m"), &prop(read, "height"));
            assert_equals(&height(10, "dm"), &prop(read, "nullableHeight"));
            assert_equals(&height(10, "cm"), &prop(read, "unionHeight"));
        },
        "{\"height\":\"10 m\",\"nullableHeight\":\"10 dm\",\"unionHeight\":\"10 cm\"}",
        &ty,
        &PhpArray::new(),
    );
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithValueObjects"), read);
            assert_equals(&height(10, "m"), &prop(read, "height"));
            assert_eq!(Value::Null, prop(read, "nullableHeight"));
            assert_eq!(Value::Int(10), prop(read, "unionHeight"));
        },
        "{\"height\":\"10 m\",\"nullableHeight\":null,\"unionHeight\":10}",
        &ty,
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithValueTransformerAndMissingProperty() {
    let reader = reader("value_transformer_missing_property", value_transformers());
    let ty = object("DummyWithValueTransformerAttributes");
    let scale = options(&[("scale", Value::Int(1))]);
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithValueTransformerAttributes"), read);
            assert_eq!(Value::Int(1), prop(read, "id"));
            assert_eq!(Value::Bool(true), prop(read, "active"));
            assert_eq!(s("DUMMY"), prop(read, "name"));
            assert_eq!(
                values(vec![Value::Int(0), Value::Int(1)]),
                prop(read, "range")
            );
        },
        "{\"active\": \"true\", \"range\": \"0..1\"}",
        &ty,
        &scale,
    );
    assert_read_with(
        &reader,
        |read| {
            assert_eq!(Value::Int(1), prop(read, "id"));
            assert_eq!(Value::Bool(false), prop(read, "active"));
            assert_eq!(s("DUMMY"), prop(read, "name"));
            assert_eq!(
                values(vec![Value::Int(10), Value::Int(20)]),
                prop(read, "range")
            );
        },
        "{}",
        &ty,
        &scale,
    );
}

#[test]
fn testReadObjectWithValueTransformerAndNullProperty() {
    let reader = reader("value_transformer_null_property", value_transformers());
    let error = reader
        .read(
            Input::String(
                b"{\"id\": \"20\", \"active\": \"true\", \"name\": null, \"range\": \"0..1\"}",
            ),
            &object("DummyWithValueTransformerAttributes"),
            &options(&[("scale", Value::Int(1))]),
        )
        .unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
    assert_eq!(
        format!(
            "Unexpected \"null\" value for \"{}::$name\".",
            model("DummyWithValueTransformerAttributes")
        ),
        error.message()
    );
}

/// `(new \ReflectionProperty($read, $name))->isInitialized($read)`, for
/// a typed property that cannot be null.
fn is_initialized(read: &Value, name: &str) -> bool {
    engine::isset_property(obj(read), name).unwrap()
}

#[test]
fn testReadObjectWithBackedEnumValueTransformerAndMissingProperty() {
    let reader = reader("backed_enum_transformer_missing", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_eq!(s("DEFAULT"), prop(read, "enum"));
            assert_eq!(s("DEFAULT"), prop(read, "nullableEnum"));
            assert!(!is_initialized(read, "requiredEnum"));
        },
        "{}",
        &object("DummyWithBackedEnumValueTransformer"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithBackedEnumValueTransformerAndMissingNullableProperty() {
    let reader = reader("backed_enum_transformer_missing_nullable", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_eq!(s("TWO"), prop(read, "enum"));
            assert_eq!(s("DEFAULT"), prop(read, "nullableEnum"));
            assert_eq!(s("TWO"), prop(read, "requiredEnum"));
        },
        "{\"enum\": 2, \"requiredEnum\": 2}",
        &object("DummyWithBackedEnumValueTransformer"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithBackedEnumValueTransformerAndMissingRequiredProperty() {
    let reader = reader("backed_enum_transformer_missing_required", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_eq!(s("TWO"), prop(read, "enum"));
            assert_eq!(s("TWO"), prop(read, "nullableEnum"));
            assert!(!is_initialized(read, "requiredEnum"));
        },
        "{\"enum\": 2, \"nullableEnum\": 2}",
        &object("DummyWithBackedEnumValueTransformer"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithBackedEnumValueTransformer() {
    let reader = reader("backed_enum_transformer", Vec::new());
    let ty = object("DummyWithBackedEnumValueTransformer");
    assert_read_with(
        &reader,
        |read| {
            assert_eq!(s("TWO"), prop(read, "enum"));
            assert_eq!(s("TWO"), prop(read, "nullableEnum"));
            assert_eq!(s("TWO"), prop(read, "requiredEnum"));
        },
        "{\"enum\": 2, \"nullableEnum\": 2, \"requiredEnum\": 2}",
        &ty,
        &PhpArray::new(),
    );
    assert_read_with(
        &reader,
        |read| {
            assert_eq!(s("TWO"), prop(read, "enum"));
            assert_eq!(Value::Null, prop(read, "nullableEnum"));
            assert_eq!(s("TWO"), prop(read, "requiredEnum"));
        },
        "{\"enum\": 2, \"nullableEnum\": null, \"requiredEnum\": 2}",
        &ty,
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithPhpDoc() {
    let reader = reader("phpdoc", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithPhpDoc"), read);
            let dummies = prop(read, "arrayOfDummies");
            let Value::Array(array) = &dummies else {
                panic!("an array: {dummies:?}");
            };
            for (_, dummy) in array.iter() {
                assert_instance_of(&model("DummyWithNameAttributes"), dummy);
            }
            assert!(array.contains_key(&Key::from("key")));
        },
        "{\"arrayOfDummies\":{\"key\":{\"@id\":10,\"name\":\"dummy\"}}}",
        &object("DummyWithPhpDoc"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectPropertyMatchingTheLegacyMissingValueMarker() {
    let reader = reader("legacy_missing_value_marker", Vec::new());
    let read = reader
        .read(
            Input::String(b"{\"name\": \"_symfony_missing_value\"}"),
            &object("ClassicDummy"),
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(s("_symfony_missing_value"), prop(&read, "name"));
}

#[test]
fn testReadObjectWithNullableProperties() {
    let reader = reader("nullable_properties", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithNullableProperties"), read);
            assert_eq!(Value::Null, prop(read, "name"));
            assert_eq!(Value::Null, prop(read, "enum"));
        },
        "{\"name\":null,\"enum\":null}",
        &object("DummyWithNullableProperties"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithExplicitNullOnNullableProperties() {
    let reader = reader("explicit_null_on_nullable", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            for name in ["name", "enum", "mixed", "list"] {
                assert_eq!(Value::Null, prop(read, name), "{name}");
            }
        },
        "{\"name\":null,\"enum\":null,\"mixed\":null,\"list\":null}",
        &object("DummyWithNullablePropertiesAndDefaults"),
        &PhpArray::new(),
    );
}

#[rstest]
#[case::name("name")]
#[case::union("union")]
#[case::enum_("enum")]
#[case::dummy("dummy")]
#[case::date("date")]
#[case::list("list")]
fn testThrowWhenReadingNullOnNonNullableProperty(#[case] property: &str) {
    let reader = reader(
        &format!("null_on_non_nullable_property_{property}"),
        Vec::new(),
    );
    let json = format!("{{\"{property}\":null}}");
    let stream = temp_stream(&json);
    let ty = object("DummyWithNonNullableProperties");
    for input in [Input::String(json.as_bytes()), Input::Stream(&stream)] {
        // objects read from a stream are lazy, so the property must be accessed
        let error = reader
            .read(input, &ty, &PhpArray::new())
            .and_then(|read| try_prop(&read, property))
            .unwrap_err();
        assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
        assert_eq!(
            format!(
                "Unexpected \"null\" value for \"{}::${property}\".",
                model("DummyWithNonNullableProperties")
            ),
            error.message()
        );
    }
}

#[rstest]
#[case::int(Type::int())]
#[case::list(list(Type::int()))]
#[case::object(object("ClassicDummy"))]
#[case::date_time_immutable(Type::object_of("DateTimeImmutable"))]
fn testThrowWhenReadingNullOnNonNullableType(#[case] ty: Type) {
    let reader = reader(
        &format!("null_on_non_nullable_type_{:x}", fxhash(&ty.to_string())),
        Vec::new(),
    );
    let stream = temp_stream("null");
    for input in [Input::String(b"null"), Input::Stream(&stream)] {
        let error = reader.read(input, &ty, &PhpArray::new()).unwrap_err();
        assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
        assert_eq!(
            format!("Unexpected \"null\" value for \"{ty}\"."),
            error.message()
        );
    }
}

/// A directory name for one case.
fn fxhash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn testThrowWhenReadingObjectFromNonArrayString() {
    let reader = reader("object_from_non_array_string", Vec::new());
    let error = reader
        .read(
            Input::String(b"\"foo\""),
            &object("ClassicDummy"),
            &PhpArray::new(),
        )
        .unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
    assert_eq!(
        format!(
            "Unexpected \"string\" value for \"{}\".",
            model("ClassicDummy")
        ),
        error.message()
    );
}

#[rstest]
#[case::active_no("{\"active\":\"no\"}")]
#[case::active_int("{\"active\":1}")]
#[case::count_string("{\"count\":\"99\"}")]
#[case::count_float("{\"count\":7.9}")]
#[case::count_bool("{\"count\":true}")]
#[case::ratio_string("{\"ratio\":\"1.5\"}")]
#[case::name_int("{\"name\":123}")]
#[case::name_bool("{\"name\":true}")]
fn testThrowWhenReadingMistypedScalarProperty(#[case] json: &str) {
    let reader = reader(&format!("mistyped_scalar_{:x}", fxhash(json)), Vec::new());
    let stream = temp_stream(json);
    let ty = object("DummyWithScalarProperties");
    for input in [Input::String(json.as_bytes()), Input::Stream(&stream)] {
        // objects read from a stream are lazy, so a property must be accessed
        let error = reader
            .read(input, &ty, &PhpArray::new())
            .and_then(|read| try_prop(&read, "name"))
            .unwrap_err();
        assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
        let Some(Previous::Thrown(previous)) = error.previous() else {
            panic!("a previous TypeError: {error:?}");
        };
        assert_eq!("TypeError", previous.class);
    }
}

#[test]
fn testReadIntegerIntoFloatProperty() {
    let reader = reader("integer_into_float", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            let Value::Float(ratio) = prop(read, "ratio") else {
                panic!("a float");
            };
            assert!((ratio - 2.0).abs() < f64::EPSILON);
        },
        "{\"ratio\":2}",
        &object("DummyWithScalarProperties"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithNullableRepeatedObjects() {
    let reader = reader("nullable_repeated_objects", Vec::new());
    let ty = object("DummyWithNullableRepeatedDummies");
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithNullableRepeatedDummies"), read);
            assert_eq!(Value::Int(1), prop(&prop(read, "first"), "id"));
            assert_eq!(Value::Int(2), prop(&prop(read, "second"), "id"));
        },
        "{\"first\":{\"id\":1,\"name\":\"a\"},\"second\":{\"id\":2,\"name\":\"b\"}}",
        &ty,
        &PhpArray::new(),
    );
    assert_read_with(
        &reader,
        |read| {
            assert_eq!(Value::Null, prop(read, "first"));
            assert_eq!(Value::Int(2), prop(&prop(read, "second"), "id"));
        },
        "{\"first\":null,\"second\":{\"id\":2,\"name\":\"b\"}}",
        &ty,
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithDateTimes() {
    let reader = reader("date_times", Vec::new());
    let ty = object("DummyWithDateTimes");
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithDateTimes"), read);
            assert_date_equals(&date("2024-11-20", None), &prop(read, "interface"));
            assert_date_equals(&date("2025-11-20", None), &prop(read, "immutable"));
            assert_date_equals(&date("2026-11-20", None), &prop(read, "union"));
        },
        "{\"interface\":\"2024-11-20\",\"immutable\":\"2025-11-20\",\"union\":\"2026-11-20\"}",
        &ty,
        &PhpArray::new(),
    );
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithDateTimes"), read);
            assert_date_equals(&date("2024-11-20", None), &prop(read, "interface"));
            assert_date_equals(&date("2025-11-20", None), &prop(read, "immutable"));
            assert_eq!(Value::Int(10), prop(read, "union"));
        },
        "{\"interface\":\"2024-11-20\",\"immutable\":\"2025-11-20\",\"union\":10}",
        &ty,
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithDateIntervals() {
    let reader = reader("date_intervals", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithDateIntervals"), read);
            let expected = DateInterval::new(b"P2Y6M1DT12H30M5S").unwrap().unwrap();
            assert_equals(&Value::new_object(expected), &prop(read, "interval"));
        },
        "{\"interval\":\"P2Y6M1DT12H30M5S\"}",
        &object("DummyWithDateIntervals"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithDateTimeZones() {
    let reader = reader("date_time_zones", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithDateTimeZones"), read);
            assert_equals(&zone("Asia/Tokyo"), &prop(read, "timezone"));
        },
        "{\"timezone\":\"Asia/Tokyo\"}",
        &object("DummyWithDateTimeZones"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadUnion() {
    let reader = reader("union", Vec::new());
    let ty = Type::union(vec![
        Type::int(),
        list(backed_enum(None)),
        object("DummyWithNameAttributes"),
    ])
    .unwrap();
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithNameAttributes"), read);
            assert_eq!(Value::Int(10), prop(read, "id"));
            assert_eq!(s("dummy"), prop(read, "name"));
        },
        "{\"@id\": 10, \"name\": \"dummy\"}",
        &ty,
        &PhpArray::new(),
    );
    assert_read(
        &reader,
        &values(vec![dummy_backed_enum("ONE"), dummy_backed_enum("TWO")]),
        "[1, 2]",
        &ty,
    );
}

#[test]
fn testReadUnionWithRepeatedObjectListType() {
    let reader = reader("union_repeated_object_list", Vec::new());
    let ty = Type::union(vec![object("ClassicDummy"), list(object("ClassicDummy"))]).unwrap();
    assert_read_with(
        &reader,
        |read| {
            let dummy = at(read, 0);
            assert_instance_of(&model("ClassicDummy"), &dummy);
            assert_eq!(Value::Int(10), prop(&dummy, "id"));
            assert_eq!(s("dummy"), prop(&dummy, "name"));
        },
        "[{\"id\":10,\"name\":\"dummy\"}]",
        &ty,
        &PhpArray::new(),
    );
}

#[test]
fn testReadUnionWithRepeatedObjectDictType() {
    let reader = reader("union_repeated_object_dict", Vec::new());
    let ty = Type::union(vec![object("ClassicDummy"), dict(object("ClassicDummy"))]).unwrap();
    assert_read_with(
        &reader,
        |read| {
            let dummy = at(read, key("key"));
            assert_instance_of(&model("ClassicDummy"), &dummy);
            assert_eq!(Value::Int(10), prop(&dummy, "id"));
            assert_eq!(s("dummy"), prop(&dummy, "name"));
        },
        "{\"key\":{\"id\":10,\"name\":\"dummy\"}}",
        &ty,
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithSyntheticProperties() {
    declare();
    let reader = JsonStreamReader::new(
        Arc::new(TransformerMap::default()),
        Arc::new(SyntheticPropertyMetadataLoader),
        stream_readers_dir("synthetic"),
        PhpArray::new(),
    );
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithSyntheticProperties"), read);
            let object = obj(read);
            object.initialize_lazy().unwrap();
            assert_eq!(0, object.properties().len());
        },
        "{\"synthetic\":true}",
        &object("DummyWithSyntheticProperties"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithVirtualProperties() {
    let reader = reader("virtual_properties", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_instance_of(&model("DummyWithVirtualProperties"), read);
            assert_eq!(s("Bob"), prop(read, "name"));
        },
        "{\"upperName\":\"ALICE\",\"writeOnlyName\":\"Bob\"}",
        &object("DummyWithVirtualProperties"),
        &PhpArray::new(),
    );
}

#[test]
fn testCreateStreamReaderFile() {
    let dir = stream_readers_dir("create_file");
    declare();
    let reader = JsonStreamReader::create(Vec::new(), Some(dir.as_bytes()));
    reader
        .read(Input::String(b"true"), &Type::bool(), &PhpArray::new())
        .unwrap();
    assert!(std::path::Path::new(&dir).exists());
    assert_eq!(1, std::fs::read_dir(&dir).unwrap().count());
}

#[test]
fn testReadNestedStream() {
    let long_text = "A".repeat(8192);
    let json = format!(
        "{{\n  \"customProperty\": \"text\",\n  \"dummies\": [\n    {{\n      \"id\": 1,\n      \"name\": \"{long_text}\"\n    }},\n    {{\n      \"id\": 2,\n      \"name\": \"{long_text}\"\n    }}\n  ],\n  \"a\": [\"{long_text}\", \"{long_text}\"]\n}}"
    );
    let reader = reader("nested_stream", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            let Value::Array(dummies) = iterator_to_array(&prop(read, "dummies")) else {
                unreachable!("iterator_to_array gives an array");
            };
            assert_eq!(2, dummies.len());
        },
        &json,
        &object("DummyWithIterable"),
        &PhpArray::new(),
    );
}

fn union(types: Vec<Type>) -> Type {
    Type::union(types).unwrap()
}

fn classic() -> Type {
    object("ClassicDummy")
}

/// `assertSame($expected, $read)` of a value without objects: its type
/// counts too.
#[track_caller]
fn assert_same(reader: &JsonStreamReader, expected: &Value, json: &str, ty: &Type) {
    assert_read_with(
        reader,
        |read| assert_eq!(expected, &iterator_to_array_if_iterable(read)),
        json,
        ty,
        &PhpArray::new(),
    );
}

fn iterator_to_array_if_iterable(value: &Value) -> Value {
    match value {
        Value::Object(object) if object.instance_of("Traversable") => iterator_to_array(value),
        _ => value.clone(),
    }
}

/// `$reader->read($json, ...)` and `$reader->read($resource, ...)`, each
/// read to its end by `walk`: the two errors.
fn errors(
    reader: &JsonStreamReader,
    json: &str,
    ty: &Type,
    walk: impl Fn(Value) -> Result<Value>,
) -> [Error; 2] {
    let stream = temp_stream(json);
    [Input::String(json.as_bytes()), Input::Stream(&stream)].map(|input| {
        reader
            .read(input, ty, &PhpArray::new())
            .and_then(&walk)
            .unwrap_err()
    })
}

/// `iterator_to_array($read)` of a `\Traversable`, `$read->$property` of
/// an object of `class`, `$read` otherwise.
fn read_lazily(read: Value, class: &str, property: &str) -> Result<Value> {
    match &read {
        Value::Object(object) if object.instance_of("Traversable") => {
            let entries = object
                .traverse()
                .expect("a Traversable")
                .map_err(Error::from_thrown)?;
            Ok(values(
                entries.into_iter().map(|(_, value)| value).collect(),
            ))
        }
        Value::Object(object) if object.instance_of(class) => try_prop(&read, property),
        _ => Ok(read),
    }
}

#[test]
fn testCreateUsesADirectorySpecificToTheInstallationByDefault() {
    let dir = crate::json_stream_writer_test::default_dir("read");
    let _ = std::fs::remove_dir_all(&dir);
    JsonStreamReader::create(Vec::new(), None)
        .read(Input::String(b"1"), &Type::int(), &PhpArray::new())
        .unwrap();
    let written = std::fs::read_dir(&dir).unwrap().count();
    let _ = std::fs::remove_dir_all(&dir);
    assert_ne!(0, written);
}

#[test]
fn testReadIntegerAsFloat() {
    let reader = reader("integer_as_float", Vec::new());
    let one = Value::Float(1.0);
    let float = Type::float;
    assert_same(&reader, &one, "1", &float());
    assert_same(&reader, &one, "1", &nullable(float()));
    assert_same(&reader, &one, "1", &union(vec![float(), Type::string()]));
    assert_same(
        &reader,
        &values(vec![one.clone(), Value::Float(2.5)]),
        "[1, 2.5]",
        &list(float()),
    );
    assert_same(
        &reader,
        &array(vec![("a", one.clone()), ("b", Value::Null)]),
        "{\"a\": 1, \"b\": null}",
        &dict(nullable(float())),
    );
    assert_same(
        &reader,
        &values(vec![one]),
        "[1]",
        &Type::iterable(Some(float()), None).unwrap(),
    );
    let float_or_int = union(vec![float(), Type::int()]);
    assert_same(&reader, &Value::Int(1), "1", &float_or_int);
    assert_same(
        &reader,
        &values(vec![Value::Int(1), Value::Float(2.5)]),
        "[1, 2.5]",
        &list(float_or_int),
    );
}

#[test]
fn testReadIntIntoUnionWithFloat() {
    let reader = reader("int_into_union_with_float", Vec::new());
    assert_same(
        &reader,
        &Value::Float(1.0),
        "1",
        &union(vec![Type::float(), classic()]),
    );
    assert_same(
        &reader,
        &Value::Int(1),
        "1",
        &union(vec![Type::float(), Type::int(), classic()]),
    );
    assert_read(
        &reader,
        &dummy_backed_enum("ONE"),
        "1",
        &union(vec![Type::float(), backed_enum(None)]),
    );
}

#[test]
fn testReadUnionOfListAndDict() {
    let reader = reader("union_of_list_and_dict", Vec::new());
    let empty = values(vec![]);
    let assert_id_at = |json: &str, ty: &Type, index: Key| {
        assert_read_with(
            &reader,
            |read| assert_eq!(Value::Int(10), prop(&at(read, index.clone()), "id")),
            json,
            ty,
            &PhpArray::new(),
        );
    };

    let ty = union(vec![list(Type::int()), dict(classic())]);
    assert_read(
        &reader,
        &values(vec![Value::Int(1), Value::Int(2)]),
        "[1,2]",
        &ty,
    );
    assert_id_at(
        "{\"a\":{\"id\":10,\"name\":\"dummy\"}}",
        &ty,
        Key::from("a"),
    );
    assert_read(&reader, &empty, "[]", &ty);
    assert_read(&reader, &empty, "{}", &ty);

    let ty = union(vec![list(classic()), int_keyed(Type::int())]);
    assert_id_at("[{\"id\":10,\"name\":\"dummy\"}]", &ty, Key::Int(0));
    assert_read(
        &reader,
        &array(vec![("3", Value::Int(1))]),
        "{\"3\":1}",
        &ty,
    );
    assert_read(&reader, &empty, "[]", &ty);
    assert_read(&reader, &empty, "{}", &ty);
}

#[test]
fn testReadUnionOfTypesThatCannotBeToldApart() {
    /// The first item is 1, the last one a dummy with the id 10.
    #[track_caller]
    fn assert_items(items: &Value) {
        let Value::Array(items) = iterator_to_array(items) else {
            unreachable!("iterator_to_array gives an array");
        };
        let items: Vec<&Value> = items.iter().map(|(_, item)| item).collect();
        assert_eq!(&Value::Int(1), items[0]);
        let last = items[items.len() - 1];
        assert_instance_of(&model("ClassicDummy"), last);
        assert_eq!(Value::Int(10), prop(last, "id"));
    }

    let reader = reader("cannot_be_told_apart", Vec::new());
    let boxed = |ty: Type| Type::generic(object("DummyWithGenerics"), vec![ty]).unwrap();
    let assert_with = |assert: &dyn Fn(&Value), json: &str, ty: &Type| {
        assert_read_with(&reader, assert, json, ty, &PhpArray::new());
    };
    let dummies = |read: &Value| prop(read, "dummies");

    let ty = union(vec![boxed(classic()), boxed(Type::int())]);
    assert_with(
        &|read| assert_items(&dummies(read)),
        "{\"dummies\":[1,{\"id\":10,\"name\":\"dummy\"}]}",
        &ty,
    );
    assert_read(&reader, &Value::Null, "null", &nullable(ty));

    assert_with(
        &|read| assert_instance_of(&model("ClassicDummy"), &at(&dummies(read), 0)),
        "{\"dummies\":[{\"id\":10,\"name\":\"dummy\"}]}",
        &union(vec![boxed(Type::object()), boxed(classic())]),
    );

    assert_with(
        &|read| assert_items(&dummies(&at(&dummies(read), 0))),
        "{\"dummies\":[{\"dummies\":[1,{\"id\":10,\"name\":\"dummy\"}]}]}",
        &union(vec![boxed(boxed(classic())), boxed(boxed(Type::int()))]),
    );

    assert_with(
        &assert_items,
        "[1,{\"id\":10,\"name\":\"dummy\"}]",
        &union(vec![list(classic()), list(Type::int())]),
    );
    assert_with(
        &assert_items,
        "{\"a\":1,\"b\":{\"id\":10,\"name\":\"dummy\"}}",
        &union(vec![dict(classic()), dict(Type::int())]),
    );
    assert_with(
        &assert_items,
        "{\"3\":1,\"5\":{\"id\":10,\"name\":\"dummy\"}}",
        &union(vec![int_keyed(classic()), int_keyed(Type::int())]),
    );

    assert_with(
        &|read| assert_instance_of(&model("DummyWithNameAttributes"), &at(read, 3)),
        "{\"3\":{\"@id\":10,\"name\":\"dummy\"}}",
        &union(vec![
            list(classic()),
            int_keyed(object("DummyWithNameAttributes")),
        ]),
    );
}

const TYPED: &str = "DummyWithTypedValueTransformers";

#[test]
fn testReadValueTransformerInput() {
    let reader = reader("value_transformer_input", Vec::new());
    assert_read_with(
        &reader,
        |read| {
            assert_eq!(s("FOO"), prop(read, "name"));
            assert_eq!(s("1"), prop(read, "id"));
            assert_eq!(Value::Float(2.0), prop(read, "ratio"));
            assert_eq!(s("1"), prop(read, "code"));
            assert_eq!(s("false"), prop(read, "flag"));
            assert_eq!(Value::Int(-1), prop(read, "count"));
        },
        "{\"name\": \"foo\", \"id\": 1, \"ratio\": 2, \"code\": 1, \"flag\": false, \"count\": null}",
        &object(TYPED),
        &PhpArray::new(),
    );

    // values decoded from streams cannot be passed by reference
    let read = reader
        .read(
            Input::String(b"{\"reference\": \"a\"}"),
            &object(TYPED),
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(s("a"), prop(&read, "reference"));

    assert_read_with(
        &reader,
        |read| assert_eq!(Value::Float(0.0), prop(read, "ratio")),
        "{\"ratio\": null}",
        &object(TYPED),
        &PhpArray::new(),
    );
}

#[rstest]
#[case::name("{\"name\": 1}", "int", "name")]
#[case::id("{\"id\": \"1\"}", "string", "id")]
#[case::ratio("{\"ratio\": \"1\"}", "string", "ratio")]
#[case::code("{\"code\": true}", "bool", "code")]
#[case::flag("{\"flag\": true}", "bool", "flag")]
#[case::count("{\"count\": \"1\"}", "string", "count")]
fn testThrowWhenValueTransformerInputHasWrongType(
    #[case] json: &str,
    #[case] given: &str,
    #[case] property: &str,
) {
    let reader = reader(&format!("transformer_input_{property}"), Vec::new());
    // objects are read lazily from streams
    for error in errors(&reader, json, &object(TYPED), |read| {
        try_prop(&read, "name")
    }) {
        assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
        assert_eq!(
            format!(
                "Unexpected \"{given}\" value for \"{}::${property}\".",
                model(TYPED)
            ),
            error.message()
        );
    }
}

fn other_backed_enum() -> Type {
    Type::enum_of(&fixture("Enum\\DummyOtherBackedEnum"), None).unwrap()
}

#[rstest]
#[case::unknown("5", backed_enum(None))]
#[case::string("\"1\"", backed_enum(None))]
#[case::in_list("[5]", list(backed_enum(None)))]
#[case::nullable_property("{\"enum\": 5}", object("DummyWithNullableProperties"))]
#[case::property("{\"enum\": \"1\"}", object("DummyWithNonNullableProperties"))]
#[case::float("1.0", backed_enum(None))]
#[case::union_of_enums("5", union(vec![backed_enum(None), other_backed_enum()]))]
fn testThrowWhenReadingInvalidBackedEnumValue(#[case] json: &str, #[case] ty: Type) {
    let case = format!("invalid_enum_{:x}", fxhash(&format!("{json}{ty}")));
    let reader = reader(&case, Vec::new());
    let class = match &ty {
        Type::Object(object) => object.get_class_name().to_owned(),
        _ => String::new(),
    };
    // collections and objects are read lazily from streams
    for error in errors(&reader, json, &ty, |read| read_lazily(read, &class, "enum")) {
        assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
        assert!(
            error.message().contains(&fixture("Enum\\DummyBackedEnum")),
            "{error}"
        );
    }
}

#[test]
fn testReadUnionOfBackedEnumAndBackingTypeWithInvalidBackingValue() {
    let reader = reader("union_of_enum_and_backing_type", Vec::new());
    let one = dummy_backed_enum("ONE");
    let enum_or_int = union(vec![backed_enum(None), Type::int()]);
    assert_read(&reader, &one, "1", &enum_or_int);
    assert_same(&reader, &Value::Int(5), "5", &enum_or_int);
    assert_read(
        &reader,
        &values(vec![one, Value::Int(5)]),
        "[1, 5]",
        &list(enum_or_int),
    );
    let with_interface = fixture("Enum\\DummyBackedEnumWithInterface");
    assert_same(
        &reader,
        &s("zz"),
        "\"zz\"",
        &union(vec![
            Type::enum_of(&with_interface, None).unwrap(),
            Type::string(),
        ]),
    );
    assert_read(
        &reader,
        &enum_case(&fixture("Enum\\DummyOtherBackedEnum"), "THREE"),
        "3",
        &union(vec![backed_enum(None), other_backed_enum()]),
    );
    assert_same(
        &reader,
        &Value::Float(5.0),
        "5",
        &union(vec![backed_enum(None), Type::float()]),
    );
    assert_same(
        &reader,
        &Value::Int(5),
        "5",
        &union(vec![backed_enum(None), Type::float(), Type::int()]),
    );
}

#[rstest]
#[case::property("DummyWithUnresolvableType")]
#[case::generics("DummyWithInvalidGenerics")]
#[case::value_transformer("DummyWithUnresolvableValueTransformerType")]
#[case::type_alias_import("DummyWithInvalidTypeAliasImport")]
fn testThrowWhenTypesCannotBeResolvedOnRead(#[case] class: &str) {
    let error = reader(&format!("unresolvable_{class}"), Vec::new())
        .read(Input::String(b"{}"), &object(class), &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a(EXCEPTION_INTERFACE), "{error}");
    assert!(
        error.message().contains(&unresolvable_message(class)),
        "{error}"
    );
}

#[rstest]
#[case::list("[]", Type::object_of("DateTimeImmutable"))]
#[case::object("{\"a\": 1}", Type::object_of("DateTimeImmutable"))]
#[case::in_list("[[]]", list(Type::object_of("DateTimeImmutable")))]
#[case::property("{\"interface\": [], \"immutable\": []}", object("DummyWithDateTimes"))]
fn testThrowWhenReadingValueObjectFromNonScalar(#[case] json: &str, #[case] ty: Type) {
    let case = format!("value_object_non_scalar_{:x}", fxhash(json));
    let reader = reader(&case, Vec::new());
    // collections and objects are read lazily from streams
    for error in errors(&reader, json, &ty, |read| {
        read_lazily(read, &model("DummyWithDateTimes"), "immutable")
    }) {
        assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
        assert!(
            error
                .message()
                .starts_with("Unexpected \"array\" value for \"DateTime"),
            "{error}"
        );
    }
}

#[test]
fn testReadSelfReferencingObjects() {
    let reader = reader("self_referencing", Vec::new());
    let assert_with = |assert: &dyn Fn(&Value), json: &str, ty: &Type| {
        assert_read_with(&reader, assert, json, ty, &PhpArray::new());
    };
    // `$value->a->b...`
    let path = |value: &Value, names: &[&str]| {
        names
            .iter()
            .fold(value.clone(), |value, name| prop(&value, name))
    };
    let keys = |value: &Value| match value {
        Value::Array(array) => array.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(),
        other => panic!("an array: {other:?}"),
    };
    let empty = values(vec![]);

    let two_selves = |read: &Value| {
        assert_instance_of(
            &model("SelfReferencingDummy"),
            &path(read, &["self", "self"]),
        );
        assert_eq!(Value::Null, path(read, &["self", "self", "self"]));
    };
    let self_dummy = object("SelfReferencingDummy");
    assert_with(
        &two_selves,
        "{\"@self\": {\"@self\": {\"@self\": null}}}",
        &self_dummy,
    );
    assert_with(
        &two_selves,
        "{\"@self\": {\"@self\": {}}}",
        &nullable(self_dummy),
    );

    assert_with(
        &|read| {
            let items = prop(read, "items");
            assert_eq!(2, keys(&items).len());
            let inner = at(&prop(&at(&items, 1), "items"), 0);
            assert_instance_of(&model("SelfReferencingDummyList"), &inner);
            assert_eq!(empty, prop(&inner, "items"));
        },
        "{\"items\": [{\"items\": []}, {\"items\": [{\"items\": []}]}]}",
        &object("SelfReferencingDummyList"),
    );

    assert_with(
        &|read| {
            let items = prop(read, "items");
            assert_eq!(vec![Key::from("a"), Key::from("b")], keys(&items));
            assert_eq!(vec![Key::from("c")], keys(&prop(&at(&items, "b"), "items")));
        },
        "{\"items\": {\"a\": {\"items\": {}}, \"b\": {\"items\": {\"c\": {\"items\": {}}}}}}",
        &object("SelfReferencingDummyDict"),
    );

    assert_with(
        &|read| {
            let value = prop(read, "value");
            let inner = prop(&at(&value, 0), "value");
            assert_instance_of(&model("SelfReferencingDummyWithUnion"), &inner);
            assert_eq!(Value::Null, prop(&inner, "value"));
            assert_eq!(empty, prop(&at(&value, 1), "value"));
        },
        "{\"value\": [{\"value\": {\"value\": null}}, {\"value\": []}]}",
        &object("SelfReferencingDummyWithUnion"),
    );

    assert_with(
        &|read| {
            let value = prop(read, "value");
            let inner = at(&prop(&at(&value, 0), "value"), "a");
            assert_instance_of(&model("SelfReferencingDummyWithCollectionUnion"), &inner);
            assert_eq!(empty, prop(&inner, "value"));
            assert_eq!(empty, prop(&at(&value, 1), "value"));
        },
        "{\"value\": [{\"value\": {\"a\": {\"value\": {}}}}, {\"value\": []}]}",
        &object("SelfReferencingDummyWithCollectionUnion"),
    );

    assert_with(
        &|read| {
            let inner = path(read, &["referenced", "referencing"]);
            assert_instance_of(&model("MutuallyReferencingDummy"), &inner);
            assert_eq!(Value::Null, prop(&inner, "referenced"));
        },
        "{\"referenced\": {\"referencing\": {\"referenced\": null}}}",
        &object("MutuallyReferencingDummy"),
    );

    assert_with(
        &|read| {
            for name in ["nullable", "nonNullable"] {
                assert_instance_of(&model("SelfReferencingDummy"), &path(read, &[name, "self"]));
            }
        },
        "{\"nullable\": {\"@self\": {}}, \"nonNullable\": {\"@self\": {}}}",
        &object("DummyWithSelfReferencingDummies"),
    );
}

#[rstest]
#[case::duplicated_key(
    INVALID_STREAM,
    "Got \"@self\" dict key twice.",
    "{\"@self\": {\"@self\": {\"@self\": null, \"@self\": {}}}}",
    object("SelfReferencingDummy")
)]
#[case::duplicated_key_under_a_nullable_root(
    INVALID_STREAM,
    "Got \"@self\" dict key twice.",
    "{\"@self\": {\"@self\": {\"@self\": null, \"@self\": {}}}}",
    nullable(object("SelfReferencingDummy"))
)]
#[case::empty_object_decoded_as_a_list(
    UNEXPECTED_VALUE,
    "JSON is not valid.",
    "{\"value\": {\"value\": {}}}",
    object("SelfReferencingDummyWithUnion")
)]
#[case::nested_too_deep_to_be_decoded(
    INVALID_STREAM,
    "Maximum stack depth of 512 exceeded.",
    &format!("{}{{}}{}", "{\"@self\":".repeat(520), "}".repeat(520)),
    object("SelfReferencingDummy")
)]
fn testReadInvalidSelfReferencingObjectFromStream(
    #[case] exception: &str,
    #[case] message: &str,
    #[case] json: &str,
    #[case] ty: Type,
) {
    let case = format!("invalid_self_{:x}", fxhash(&format!("{json}{ty}")));
    let reader = reader(&case, Vec::new());
    let property = if json.starts_with("{\"value\"") {
        "value"
    } else {
        "self"
    };
    let stream = temp_stream(json);
    let mut read = reader.read(Input::Stream(&stream), &ty, &PhpArray::new());
    let error = loop {
        read = match read {
            Err(error) => break error,
            Ok(Value::Null) => panic!("no exception"),
            Ok(value) => try_prop(&value, property),
        };
    };
    assert!(error.is_a(exception), "{error}");
    assert!(error.message().contains(message), "{error}");
}

/// `$dummy = $dummy->$name` until it is null.
fn walk_property(mut dummy: Value, names: &[&str]) {
    while dummy != Value::Null {
        for name in names {
            if dummy != Value::Null {
                dummy = prop(&dummy, name);
            }
        }
    }
}

/// `$dummy = $dummy->items[...]`, the last item, until there is none.
fn walk_items(mut dummy: Value) {
    loop {
        let Value::Array(items) = iterator_to_array(&prop(&dummy, "items")) else {
            unreachable!("iterator_to_array gives an array");
        };
        match items.iter().last() {
            Some((_, item)) => dummy = item.clone(),
            None => return,
        }
    }
}

/// `$walkUnion`.
fn walk_union(mut value: Value) {
    loop {
        value = match &value {
            Value::Object(_) => prop(&value, "value"),
            Value::Array(items) => items.get(&Key::Int(0)).cloned().unwrap_or(Value::Null),
            _ => return,
        };
    }
}

#[rstest]
#[case::nullable_property(object("SelfReferencingDummy"), ["{\"@self\":", "}"], |read| walk_property(read, &["self"]))]
#[case::nullable_root(nullable(object("SelfReferencingDummy")), ["{\"@self\":", "}"], |read| walk_property(read, &["self"]))]
#[case::union_with_a_collection_first(union(vec![object("SelfReferencingDummy"), list(object("SelfReferencingDummy"))]), ["{\"@self\":", "}"], |read| walk_property(read, &["self"]))]
#[case::union_with_a_list_first_objects(object("SelfReferencingDummyWithUnion"), ["{\"value\":", "}"], walk_union)]
#[case::union_with_a_list_first_lists(object("SelfReferencingDummyWithUnion"), ["{\"value\":[", "]}"], walk_union)]
#[case::list_property(object("SelfReferencingDummyList"), ["{\"items\":[", "]}"], walk_items)]
#[case::dict_property(object("SelfReferencingDummyDict"), ["{\"items\":{\"a\":", "}}"], walk_items)]
#[case::iterable_property(object("SelfReferencingDummyIterable"), ["{\"items\":[", "]}"], walk_items)]
#[case::mutual_references(object("MutuallyReferencingDummy"), ["{\"referenced\":{\"referencing\":", "}}"], |read| walk_property(read, &["referenced", "referencing"]))]
fn testReadTimeOfSelfReferencingObjectsFromStreamDoesNotDependOnDepth(
    #[case] ty: Type,
    #[case] nest: [&str; 2],
    #[case] walk: fn(Value),
) {
    let case = format!("time_of_{:x}", fxhash(&format!("{ty}{}", nest[0])));
    let reader = reader(&case, Vec::new());
    let time_of_read = |depth: usize| {
        // a padding nested at the deepest level, that each level would
        // otherwise read again
        let stream = temp_stream(&format!(
            "{}{{\"padding\":[{}[]]}}{}",
            nest[0].repeat(depth),
            "[],".repeat(5999),
            nest[1].repeat(depth)
        ));
        let start = std::time::Instant::now();
        walk(
            reader
                .read(Input::Stream(&stream), &ty, &PhpArray::new())
                .unwrap(),
        );
        start.elapsed().as_secs_f64()
    };
    time_of_read(1);

    let shallow = time_of_read(10);
    let deep = time_of_read(100);
    // reading each level again would make 10 times as many levels cost
    // about 10 times as much
    assert!(
        deep < 4.0f64.mul_add(shallow, 0.1),
        "Reading 100 levels took {deep:.2}s, against {shallow:.2}s for 10 levels."
    );
}
