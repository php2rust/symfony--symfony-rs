//! Port of symfony/json-streamer Tests/JsonStreamReaderTest.php.
//!
//! Each test reads with a directory of its own (upstream's tests share one
//! and run one at a time). `assertRead()` reads the JSON as a string and
//! from a `php://temp` stream, as upstream does; an object read from a
//! stream is a lazy ghost, initialized when a property is first read.
//!
//! Upstream: symfony/json-streamer Tests/JsonStreamReaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};
use php2rs_rustfony_json_streamer::exception::Previous;
use php2rs_rustfony_json_streamer::json_stream_reader::Input;
use php2rs_rustfony_json_streamer::mapping::{
    Context, Metadata, PropertyMetadata, PropertyMetadataLoaderInterface,
};
use php2rs_rustfony_json_streamer::stream::Stream;
use php2rs_rustfony_json_streamer::transformers::{Transformer, TransformerMap};
use php2rs_rustfony_json_streamer::{Error, JsonStreamReader, Result};
use rstest::rstest;
use symfony_type_info::{IsList, Type};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Ulid, Uuid};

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
        &php2rs_compatibility_tools::value::object::StdClass::object(foo),
        "{\"foo\": \"bar\"}",
        &Type::object(),
    );
    for ty in [nullable(Type::object()), object_or_string()] {
        let mut foo = PhpArray::new();
        foo.insert("foo", s("bar"));
        assert_read(
            &reader,
            &php2rs_compatibility_tools::value::object::StdClass::object(foo),
            "{\"foo\": \"bar\"}",
            &ty,
        );
    }
    assert_read(&reader, &Value::Null, "null", &nullable(Type::object()));
    assert_read(&reader, &s("baz"), "\"baz\"", &object_or_string());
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
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
}

fn object_or_string() -> Type {
    Type::union(vec![Type::object(), Type::string()]).unwrap()
}

#[rstest]
#[case("[1 0]")]
#[case("[_]")]
#[case("[[1}]")]
fn testReadCollectionWithInvalidElementFromStream(#[case] json: &str) {
    let case = format!("invalid_element_{:x}", fxhash(json));
    let error = read_stream(&reader(&case, Vec::new()), json, &list(Type::int())).unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
}

#[rstest]
#[case("{\"id\":1,\"extra\":[1 2 _],\"name\":\"x\"}")]
#[case("{\"id\":1,\"extra\":[},\"name\":\"x\"}")]
#[case::unpaired_surrogate("{\"id\":1,\"extra\":\"\\uD800\",\"name\":\"x\"}")]
fn testReadObjectWithInvalidUnknownPropertyFromStream(#[case] json: &str) {
    let case = format!("invalid_unknown_{:x}", fxhash(json));
    let error = read_stream(&reader(&case, Vec::new()), json, &classic())
        .and_then(|read| try_prop(&read, "id"))
        .unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
}

/// `$reader->read($this->createStream($json), $type)`.
fn read_stream(reader: &JsonStreamReader, json: &str, ty: &Type) -> Result<Value> {
    reader.read(Input::Stream(&temp_stream(json)), ty, &PhpArray::new())
}

/// `(new \ReflectionClass($value))->isUninitializedLazyObject($value)`.
fn is_uninitialized(value: &Value) -> bool {
    symfony_php_classes::is_uninitialized_lazy_object(obj(value))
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

/// The anonymous loader of `testReadObjectWithQuotedPropertyName`.
struct QuotedNameLoader;

impl PropertyMetadataLoaderInterface for QuotedNameLoader {
    fn load(&self, _class_name: &str, _options: &PhpArray, _context: &Context) -> Result<Metadata> {
        let mut metadata = Metadata::default();
        metadata.set(
            "key",
            PropertyMetadata::new(Some("a'b\\c".to_owned()), Type::int(), Vec::new()),
        );
        Ok(metadata)
    }
}

#[test]
fn testReadObjectWithQuotedPropertyName() {
    declare();
    let reader = JsonStreamReader::new(
        Arc::new(TransformerMap::default()),
        Arc::new(QuotedNameLoader),
        stream_readers_dir("quoted_property_name"),
        PhpArray::new(),
    );
    let read = reader
        .read(
            Input::String(b"{\"key\":7}"),
            &Type::object_of("stdClass"),
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        array(vec![("a'b\\c", Value::Int(7))]),
        Value::Array(obj(&read).properties())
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
fn testReadEmptyArrayAsDictOrObject() {
    let reader = reader("empty_array_as_dict_or_object", Vec::new());
    let empty = || Value::Array(PhpArray::new());
    assert_read(
        &reader,
        &array(vec![("a", empty())]),
        "{\"a\": []}",
        &dict(dict(Type::int())),
    );
    assert_read_with(
        &reader,
        |read| assert_eq!(empty(), prop(read, "dummies")),
        "{\"dummies\": []}",
        &object("DummyWithNestedDictDummies"),
        &PhpArray::new(),
    );
    assert_read_with(
        &reader,
        |read| assert_eq!(Value::Int(1), prop(read, "id")),
        "[]",
        &object("ClassicDummy"),
        &PhpArray::new(),
    );
    assert_read_with(
        &reader,
        |read| {
            let Value::Array(read) = read else {
                panic!("{read:?}");
            };
            assert_eq!(Value::Int(1), prop(read.get(&"a".into()).unwrap(), "id"));
        },
        "{\"a\": []}",
        &dict(object("ClassicDummy")),
        &PhpArray::new(),
    );
    assert_read(
        &reader,
        &values(vec![empty(), Value::Null]),
        "[[], null]",
        &list(nullable(dict(Type::int()))),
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
fn testReadObjectKeepsDefaultValueOfMissingProperties() {
    assert_read_with(
        &reader("missing_properties", Vec::new()),
        |read| {
            assert_eq!(Value::Int(1), prop(read, "id"));
            assert_eq!(s("dummy"), prop(read, "name"));
        },
        "{}",
        &classic(),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectPreservesMissingValueSentinel() {
    assert_read_with(
        &reader("missing_value_sentinel", Vec::new()),
        |read| assert_eq!(s("_symfony_missing_value"), prop(read, "name")),
        "{\"name\":\"_symfony_missing_value\"}",
        &classic(),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithInvalidPropertyType() {
    let error = reader("invalid_property_type", Vec::new())
        .read(
            Input::String(b"{\"id\":\"not an int\"}"),
            &classic(),
            &PhpArray::new(),
        )
        .unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
    assert!(
        error
            .message()
            .contains(&format!("{}::$id of type int", model("ClassicDummy"))),
        "{error}"
    );
    assert!(
        matches!(error.previous(), Some(Previous::Thrown(previous)) if previous.class == "TypeError"),
        "{error:?}"
    );
}

#[test]
fn testReadObjectDoesNotWrapValueTransformerTypeError() {
    let error = reader("transformer_type_error", value_transformers())
        .read(
            Input::String(
                b"{\"id\":\"20\",\"active\":\"true\",\"name\":\"name\",\"range\":[\"not\",\"a\",\"string\"]}",
            ),
            &object("DummyWithValueTransformerAttributes"),
            &options(&[("scale", Value::Int(1))]),
        )
        .unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
    assert!(
        error.message().contains(&format!(
            "Unexpected \"array\" value for \"{}::$range\".",
            model("DummyWithValueTransformerAttributes")
        )),
        "{error}"
    );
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
fn testReadObjectWithBcMathNumber() {
    assert_read_with(
        &reader("bcmath_number", Vec::new()),
        |read| {
            assert_instance_of(&model("DummyWithBcMathNumber"), read);
            let number = prop(read, "number");
            assert_instance_of("BcMath\\Number", &number);
            assert_eq!("3.14", obj(&number).to_php_string().unwrap().to_string());
        },
        "{\"number\":\"3.14\"}",
        &object("DummyWithBcMathNumber"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithGmpNumber() {
    assert_read_with(
        &reader("gmp_number", Vec::new()),
        |read| {
            assert_instance_of(&model("DummyWithGmpNumber"), read);
            let gmp = prop(read, "gmp");
            assert_instance_of("GMP", &gmp);
            assert_eq!(
                "99999999999999999999",
                obj(&gmp).to_php_string().unwrap().to_string()
            );
        },
        "{\"gmp\":\"99999999999999999999\"}",
        &object("DummyWithGmpNumber"),
        &PhpArray::new(),
    );
}

/// The uids of the tests with `DummyWithUids`.
fn uids() -> [(&'static str, Uid); 3] {
    let uuid = |text: &str| Uid::Uuid(Uuid::from_string(text.as_bytes()).unwrap());
    [
        ("uuid", uuid("a7613e0a-5986-4f29-b3f8-3b6f8e5e6b40")),
        ("uuidV7", uuid("018f7a5e-3c1e-7a4e-8b1a-2c3d4e5f6a7b")),
        (
            "ulid",
            Uid::Ulid(Ulid::from_string(b"01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap()),
        ),
    ]
}

fn assert_read_uids(case: &str, json: &str) {
    assert_read_with(
        &reader(case, Vec::new()),
        |read| {
            assert_instance_of(&model("DummyWithUids"), read);
            for (name, uid) in uids() {
                assert_eq!(Some(uid), UidValue::of(&prop(read, name)));
            }
        },
        json,
        &object("DummyWithUids"),
        &PhpArray::new(),
    );
}

#[test]
fn testReadObjectWithUids() {
    assert_read_uids(
        "uids",
        "{\"uuid\":\"a7613e0a-5986-4f29-b3f8-3b6f8e5e6b40\",\"uuidV7\":\"018f7a5e-3c1e-7a4e-8b1a-2c3d4e5f6a7b\",\"ulid\":\"01ARZ3NDEKTSV4RRFFQ69G5FAV\"}",
    );
}

#[test]
fn testReadObjectWithUidsUsingNonCanonicalFormat() {
    let entries =
        uids().map(|(name, uid)| format!("\"{name}\":\"{}\"", uid.as_abstract().to_base58()));
    assert_read_uids("uids_base58", &format!("{{{}}}", entries.join(",")));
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

/// The files' names hold the format version; the Rust reader never runs a
/// generated file.
#[test]
fn testIgnoreStreamReadersGeneratedByPreviousVersions() {
    declare();
    let dir = stream_readers_dir("previous_versions");
    std::fs::create_dir_all(&dir).unwrap();
    // `hash('xxh128', (string) Type::bool())`
    let hash = "54486c840b3e8281a1edca5cdd0b9a69";
    for suffix in ["json", "json.stream"] {
        std::fs::write(
            format!("{dir}/{hash}.{suffix}.php"),
            "<?php return static function () { return \"STALE\"; };",
        )
        .unwrap();
    }
    let reader = JsonStreamReader::create(Vec::new(), Some(dir.as_bytes()));
    assert_read(&reader, &Value::Bool(true), "true", &Type::bool());
    assert_eq!(4, std::fs::read_dir(&dir).unwrap().count());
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
fn testReadStreamCollectionItemsAtOnce() {
    let reader = reader("items_at_once", Vec::new());

    let items = read_stream(
        &reader,
        "[{\"id\":1,\"name\":\"a\"},{\"id\":2,\"name\":\"b\"}]",
        &list(classic()),
    )
    .unwrap();
    assert!(!is_uninitialized(&at(&items, 0)));
    assert_eq!(Value::Int(1), prop(&at(&items, 0), "id"));
    assert_eq!(Value::Int(2), prop(&at(&items, 1), "id"));

    let read = read_stream(
        &reader,
        "{\"dummies\":[{\"id\":1,\"name\":\"a\"}],\"dummy\":{\"id\":2,\"name\":\"b\"}}",
        &object("DummyWithDummiesAndDummy"),
    )
    .unwrap();
    assert!(is_uninitialized(&read));
    let first = at(&prop(&read, "dummies"), 0);
    assert!(!is_uninitialized(&first));
    assert_eq!(Value::Int(1), prop(&first, "id"));
    assert_eq!(Value::Int(2), prop(&prop(&read, "dummy"), "id"));

    let read = read_stream(
        &reader,
        "{\"dummy\":{\"id\":2,\"name\":\"b\"},\"dummies\":[{\"id\":1,\"name\":\"a\"}]}",
        &object("DummyWithDummyAndDummies"),
    )
    .unwrap();
    let first = at(&prop(&read, "dummies"), 0);
    assert!(!is_uninitialized(&first));
    assert_eq!(Value::Int(1), prop(&first, "id"));
    assert_eq!(Value::Int(2), prop(&prop(&read, "dummy"), "id"));
}

/// `[{"id":7}]` read as a list of `class`, whose constructor throws.
fn assert_read_without_constructor(case: &str, class: &str) {
    let read = read_stream(
        &reader(case, Vec::new()),
        "[{\"id\":7}]",
        &list(object(class)),
    )
    .unwrap();
    let item = at(&read, 0);
    assert_eq!(Value::Int(7), prop(&item, "id"));
    assert!(!is_uninitialized(&item));
}

#[test]
fn testReadStreamCollectionItemsWithoutCallingRequiredConstructor() {
    assert_read_without_constructor("required_constructor", "DummyWithRequiredConstructor");
}

#[test]
fn testReadStreamCollectionItemsWithoutCallingPrivateConstructor() {
    assert_read_without_constructor("private_constructor", "DummyWithPrivateConstructor");
}

#[test]
fn testReadStreamCollectionItemsWithoutCallingConstructor() {
    assert_read_without_constructor("constructor", "DummyWithConstructor");
}

/// `{classic}` in a message is `ClassicDummy::class`.
#[rstest]
#[case("[1]", list(classic()), "Unexpected \"int\" value for \"{classic}\".")]
#[case(
    "[[1]]",
    list(classic()),
    "Unexpected \"array\" value for \"{classic}\"."
)]
#[case(
    "[{\"dummy\":[1]}]",
    list(object("DummyWithDummyAndDummies")),
    "Unexpected \"array\" value for \"{classic}\"."
)]
#[case(
    "[{\"dummies\":{\"a\":{}}}]",
    list(object("DummyWithDummyAndDummies")),
    "Unexpected \"stdClass\" value for \"list<{classic}>\"."
)]
#[case(
    "[{\"0\":1}]",
    list(list(Type::int())),
    "Unexpected \"stdClass\" value for \"list<int>\"."
)]
#[case(
    "[[1]]",
    list(dict(Type::int())),
    "Unexpected \"array\" value for \"array<string, int>\"."
)]
#[case(
    "[[1]]",
    list(nullable(classic())),
    "Unexpected \"array\" value for \"{classic}|null\"."
)]
#[case(
    "[{\"id\":{\"a\":1}}]",
    list(classic()),
    "Unexpected \"stdClass\" value for \"int\"."
)]
#[case(
    "[[{\"a\":1}]]",
    list(list(Type::int())),
    "Unexpected \"stdClass\" value for \"int\"."
)]
#[case(
    "[[[{\"a\":1}]]]",
    list(list(Type::int())),
    "Unexpected \"array\" value for \"int\"."
)]
#[case("[{\"a\":{\"b\":1}}]", list(dict(union(vec![Type::int(), Type::string()]))), "Unexpected \"stdClass\" value for \"int|string\".")]
#[case(
    "[null]",
    list(classic()),
    "Unexpected \"null\" value for \"{classic}\"."
)]
#[case(
    "[{\"immutable\":{}}]",
    list(object("DummyWithDateTimes")),
    "Unexpected \"stdClass\" value for \"DateTimeImmutable\"."
)]
fn testReadStreamCollectionItemsAtOnceWithInvalidItem(
    #[case] json: &str,
    #[case] ty: Type,
    #[case] message: &str,
) {
    let case = format!("invalid_item_{:x}", fxhash(&format!("{json}{ty}")));
    let error = read_stream(&reader(&case, Vec::new()), json, &ty).unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
    let message = message.replace("{classic}", &model("ClassicDummy"));
    assert!(error.message().contains(&message), "{error}");
}

#[test]
fn testReadStreamCollectionItemsContainingMixedValues() {
    let read = read_stream(
        &reader("mixed_items", Vec::new()),
        "[{\"a\":{\"b\":[{\"c\":1}]}}]",
        &list(dict(Type::mixed())),
    )
    .unwrap();
    let c = values(vec![array(vec![("c", Value::Int(1))])]);
    assert_eq!(
        values(vec![array(vec![("a", array(vec![("b", c)]))])]),
        read
    );
}

#[test]
fn testReadStreamCollectionItemsAtOnceSetNullValues() {
    let read = read_stream(
        &reader("null_items", Vec::new()),
        "[{\"name\":null},{}]",
        &list(object("DummyWithNullablePropertyWithDefault")),
    )
    .unwrap();
    assert_eq!(Value::Null, prop(&at(&read, 0), "name"));
    assert_eq!(s("default"), prop(&at(&read, 1), "name"));
}

#[test]
fn testReadStreamCollectionItemsContainingIterableLazily() {
    let read = read_stream(
        &reader("iterable_items", Vec::new()),
        "[{\"customProperty\":\"foo\",\"dummies\":[{\"id\":1,\"name\":\"a\"}]}]",
        &list(object("DummyWithIterable")),
    )
    .unwrap();
    let item = at(&read, 0);
    assert!(is_uninitialized(&item));
    assert_eq!(s("foo"), prop(&item, "customProperty"));
    let dummies = iterator_to_array(&prop(&item, "dummies"));
    assert_eq!(Value::Int(1), prop(&at(&dummies, 0), "id"));
}

#[test]
fn testReadStreamSelfReferencingCollectionItemsAtOnce() {
    let read = read_stream(
        &reader("self_referencing_items", Vec::new()),
        "{\"items\":{\"a\":{\"items\":{\"b\":{\"items\":{}}}}}}",
        &object("SelfReferencingDummyList"),
    )
    .unwrap();
    let inner = at(&prop(&at(&prop(&read, "items"), "a"), "items"), "b");
    assert_instance_of(&model("SelfReferencingDummyList"), &inner);
    assert_eq!(values(vec![]), prop(&inner, "items"));
}

#[rstest]
#[case("[{\"id\":3,\"\\u0000extra\":1}]", list(classic()), None)]
#[case("[{\"id\":3,\"extra\":{\"\\u0000key\":1}}]", list(classic()), None)]
#[case("[{\"\\u0000key\":{\"id\":3}}]", list(dict(classic())), Some("\0key"))]
#[case("[{\"\\u0000id\":3}]", list(object("DummyWithNulName")), None)]
#[case(
    "[{\"id\":3,\"\\u0000extra\":1}]",
    list(object("DummyWithRequiredConstructor")),
    None
)]
fn testReadStreamCollectionItemsWithNulKeys(
    #[case] json: &str,
    #[case] ty: Type,
    #[case] dict_key: Option<&str>,
) {
    let case = format!("nul_keys_{:x}", fxhash(&format!("{json}{ty}")));
    let read = read_stream(&reader(&case, Vec::new()), json, &ty).unwrap();
    let item = at(&read, 0);
    let item = dict_key.map_or_else(|| item.clone(), |key| at(&item, key));
    assert_eq!(Value::Int(3), prop(&item, "id"));
}

#[rstest]
#[case("[{\"dummies\":[{\"id\":1},{\"id\":2}]}]", &["0", "1"])]
#[case("[{\"dummies\":{\"first\":{\"id\":1},\"second\":{\"id\":2}}}]", &["first", "second"])]
fn testReadStreamCollectionItemsContainingGenericCollections(
    #[case] json: &str,
    #[case] keys: &[&str],
) {
    let case = format!("generic_items_{:x}", fxhash(json));
    let read = read_stream(
        &reader(&case, Vec::new()),
        json,
        &list(object("DummyWithGenericDummies")),
    )
    .unwrap();
    let Value::Array(dummies) = prop(&at(&read, 0), "dummies") else {
        panic!("an array");
    };
    let ids: Vec<(Key, Value)> = dummies
        .iter()
        .map(|(key, dummy)| (key.clone(), prop(dummy, "id")))
        .collect();
    let expected: Vec<(Key, Value)> = keys
        .iter()
        .zip(1..)
        .map(|(name, id)| (key(name), Value::Int(id)))
        .collect();
    assert_eq!(expected, ids);
}

#[rstest]
#[case("[{\"id\":1,\"id\":2}]", list(classic()))]
#[case("[{\"id\":1,\"\\u0069d\":2}]", list(classic()))]
#[case("[{\"id\":1,\"name\":\"a:b\",\"id\":2}]", list(classic()))]
#[case("{\"first\":{\"id\":1,\"id\":2}}", dict(classic()))]
#[case(
    "[{\"dummy\":{\"id\":1,\"id\":2}}]",
    list(object("DummyWithDummyAndDummies"))
)]
#[case(
    "[{\"dummies\":[{\"id\":1,\"id\":2}]}]",
    list(object("DummyWithDummiesAndDummy"))
)]
#[case("[[{\"id\":1,\"id\":2}]]", list(list(classic())))]
#[case("[{\"left\":{\"id\":1},\"left\":{\"id\":2}}]", list(dict(classic())))]
#[case("[{\"3\":{\"id\":1,\"id\":2}}]", list(int_keyed(classic())))]
#[case("[{\"id\":1,\"id\":2}]", list(nullable(classic())))]
#[case(
    "[{\"dummies\":{\"first\":{\"id\":1,\"id\":2}}}]",
    list(object("DummyWithGenericDummies"))
)]
#[case(
    "[{\"items\":{\"a\":{\"items\":{\"b\":{\"items\":{},\"items\":{}}}}}}]",
    list(object("SelfReferencingDummyList"))
)]
#[case(
    "[{\"dummies\":[{\"id\":1}],\"dummies\":[]}]",
    list(object("DummyWithDummiesAndDummy"))
)]
#[case(
    "[{\"dummies\":{\"first\":{\"id\":1}},\"dummies\":[]}]",
    list(object("DummyWithGenericDummies"))
)]
#[case(
    "[{\"items\":{\"a\":{\"items\":{}}},\"items\":{\"a\":{}}}]",
    list(object("SelfReferencingDummyList"))
)]
// the padding makes the collection that contains the duplicated key large
// enough to be skipped when splitting its parent
#[case(&format!("[{{\"items\":{{\"a\":{{\"items\":{{\"b\":{{\"items\":{{}},\"items\":{{}}}},\"unmapped\":[{}[]]}}}}}}}}]", "[],".repeat(200)), list(object("SelfReferencingDummyDict")))]
#[case(
    "[{\"@self\":null,\"@self\":{}}]",
    list(object("SelfReferencingDummy"))
)]
#[case(
    "[{\"dummy\":null,\"dummy\":{\"id\":1}}]",
    list(object("DummyWithDummyAndDummies"))
)]
#[case(
    "[{\"dummies\":null,\"dummies\":[]}]",
    list(object("DummyWithDummyAndDummies"))
)]
fn testReadStreamCollectionItemsRejectDuplicateKeys(#[case] json: &str, #[case] ty: Type) {
    let case = format!("duplicate_keys_{:x}", fxhash(&format!("{json}{ty}")));
    let error = read_stream(&reader(&case, Vec::new()), json, &ty).unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(error.message().contains("dict key twice"), "{error}");
}

#[test]
fn testReadStreamCollectionItemsRejectDuplicateKeysWhenReadLazily() {
    // keys starting with a NUL byte cannot be decoded at once, so the item
    // is read lazily
    let error = read_stream(
        &reader("duplicate_keys_lazily", Vec::new()),
        "[{\"id\":3,\"\\u0000extra\":1,\"\\u0000extra\":2}]",
        &list(classic()),
    )
    .and_then(|read| try_prop(&at(&read, 0), "id"))
    .unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(error.message().contains("dict key twice"), "{error}");
}

#[test]
fn testReadStreamCollectionItemsWithNumericStreamedObject() {
    let reader = reader("numeric_streamed_object", Vec::new());
    let ty = list(object("DummyWithNumericStreamedObject"));
    let read = read_stream(&reader, "[{\"0\":{\"id\":3}}]", &ty).unwrap();
    assert_eq!(Value::Int(3), prop(&prop(&at(&read, 0), "dummy"), "id"));

    let error = read_stream(&reader, "[{\"0\":{\"id\":1,\"id\":2}}]", &ty).unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(error.message().contains("dict key twice"), "{error}");
}

#[test]
fn testReadStreamCollectionItemsAllowDuplicateKeysInUnknownValues() {
    let read = read_stream(
        &reader("duplicate_unknown_keys", Vec::new()),
        "[{\"unknown\":{\"id\":1,\"id\":2},\"id\":3}]",
        &list(classic()),
    )
    .unwrap();
    let item = at(&read, 0);
    assert_eq!(Value::Int(3), prop(&item, "id"));
    assert!(!is_uninitialized(&item));
}

#[test]
fn testReadStreamCollectionItemsWithDuplicateKeysInUnknownValuesRejectInvalidValues() {
    let error = read_stream(
        &reader("duplicate_unknown_keys_invalid", Vec::new()),
        "[{\"id\":\"notint\",\"unknown\":{\"a\":1,\"a\":2}}]",
        &list(classic()),
    )
    .unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
    assert!(
        error.message().contains("Cannot assign string to property"),
        "{error}"
    );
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
#[case::object_with_duplicated_keys_decoded_as_a_list(
    UNEXPECTED_VALUE,
    "JSON is not valid.",
    "{\"value\": {\"value\": {\"0\": null, \"0\": null}}}",
    object("SelfReferencingDummyWithUnion")
)]
#[case::invalid_value_nested_in_a_nullable_property(
    INVALID_STREAM,
    "JSON is not valid: Syntax error",
    "{\"@self\": {\"@self\": {\"@self\": {\"a\" 1}}}}",
    object("SelfReferencingDummy")
)]
#[case::nested_too_deep(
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
    #[values(
        Document::Single,
        Document::ItemWithDuplicatedKeys,
        Document::ItemWithNulKeys
    )]
    document: Document,
) {
    let case = format!(
        "time_of_{:x}",
        fxhash(&format!("{ty}{}{document:?}", nest[0]))
    );
    let reader = reader(&case, Vec::new());
    let ty = if document == Document::Single {
        ty
    } else {
        list(ty)
    };
    let time_of_read = |depth: usize| {
        // a padding nested at the deepest level, that each level would
        // otherwise read again
        let json = document.of(nest, depth, &format!("[{}[]]", "[],".repeat(5999)));
        let stream = temp_stream(&json);
        let start = std::time::Instant::now();
        let read = reader
            .read(Input::Stream(&stream), &ty, &PhpArray::new())
            .unwrap();
        walk(match document {
            Document::Single => read,
            _ => at(&read, 0),
        });
        start.elapsed().as_secs_f64()
    };
    time_of_read(1);

    let shallow = time_of_read(20);
    let deep = time_of_read(200);
    // reading each level again would make 10 times as many levels cost
    // about 10 times as much
    assert!(
        deep < 4.0f64.mul_add(shallow, 0.1),
        "Reading 200 levels took {deep:.2}s, against {shallow:.2}s for 20 levels."
    );
}

/// Upstream's three data providers of the test above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Document {
    /// `provideDeeplyNestedSelfReferencingDocuments`.
    Single,
    /// `provideDeeplyNestedSelfReferencingItems`: a duplicated key in an
    /// unmapped value is accepted, but it makes the reader validate the
    /// items that it reads at once.
    ItemWithDuplicatedKeys,
    /// `provideDeeplyNestedSelfReferencingItemsWithNulKeys`: keys starting
    /// with a NUL byte cannot be decoded as object properties, so the
    /// items fall back to their stream providers.
    ItemWithNulKeys,
}

impl Document {
    fn of(self, nest: [&str; 2], depth: usize, padding: &str) -> String {
        let document = |padding: &str| {
            format!(
                "{}{{\"padding\":{padding}}}{}",
                nest[0].repeat(depth),
                nest[1].repeat(depth)
            )
        };
        match self {
            Self::Single => document(padding),
            Self::ItemWithDuplicatedKeys => format!(
                "[{}]",
                document(&format!("{padding},\"unmapped\":{{\"a\":1,\"a\":2}}"))
            ),
            Self::ItemWithNulKeys => format!(
                "[{}]",
                document(&format!("{{\"\\u0000unmapped\":1,\"padding\":{padding}}}"))
            ),
        }
    }
}
