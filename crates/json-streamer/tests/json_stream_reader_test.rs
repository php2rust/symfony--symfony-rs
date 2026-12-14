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
use crate::json_stream_writer_test::{array, key, values};
use crate::support::{assert_date_equals, date, options, zone};
use crate::write::stream_writer_generator_test::{backed_enum, dict, list, nullable, object};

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
