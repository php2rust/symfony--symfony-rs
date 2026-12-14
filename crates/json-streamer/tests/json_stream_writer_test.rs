//! Port of symfony/json-streamer Tests/JsonStreamWriterTest.php.
//!
//! Each test writes to a directory of its own (upstream's tests share one
//! and run one at a time).
//!
//! Upstream: symfony/json-streamer Tests/JsonStreamWriterTest.php

use std::sync::Arc;

use php_date::DateTimeZone;
use php_value::date_interval::DateInterval;
use php_value::{Key, PhpArray, PhpObject, Thrown, Value};
use rstest::rstest;
use symfony_json_streamer::exception::Previous;
use symfony_json_streamer::transformer::{
    DateIntervalValueObjectTransformer, DateTimeValueObjectTransformer,
    PropertyValueTransformerInterface,
};
use symfony_json_streamer::transformers::{Transformer, TransformerMap};
use symfony_json_streamer::{JsonStreamWriter, Result};
use symfony_type_info::{IsList, Type};

use crate::declared::{declare, enum_case, fixture, model, new, set, value};
use crate::fixtures::{
    BooleanToStringValueTransformer, DoubleIntAndCastToStringValueTransformer,
    HeightValueObjectTransformer, SyntheticPropertyMetadataLoader, property, transformer_class,
    value_object,
};
use crate::support::{Traversable, date};
use crate::write::stream_writer_generator_test::{dict, list, nullable, object};

const NOT_ENCODABLE: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\NotEncodableValueException";

/// `sys_get_temp_dir().'/symfony_json_streamer_test/stream_writer'`, one
/// per test, emptied.
pub(crate) fn stream_writers_dir(case: &str) -> String {
    let dir = std::env::temp_dir()
        .join("symfony_json_streamer_test")
        .join("json_stream_writer")
        .join(case);
    let _ = std::fs::remove_dir_all(&dir);
    dir.to_string_lossy().into_owned()
}

/// PHP's array key: a decimal integer string is an int key.
pub(crate) fn key(name: &str) -> Key {
    match name.parse::<i64>() {
        Ok(i) if i.to_string() == name => Key::Int(i),
        _ => Key::from(name),
    }
}

/// `[$key => $value, ...]`.
pub(crate) fn array(entries: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (name, value) in entries {
        array.insert(key(name), value);
    }
    Value::Array(array)
}

/// `[$value, ...]`.
pub(crate) fn values(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn s(text: &str) -> Value {
    Value::string(text)
}

fn dummy(name: &str) -> Value {
    value(&model(name), &[])
}

fn backed_enum() -> Type {
    Type::enum_of(&fixture("Enum\\DummyBackedEnum"), None).unwrap()
}

fn one() -> Value {
    enum_case(&fixture("Enum\\DummyBackedEnum"), "ONE")
}

fn writer(case: &str, transformers: Vec<(String, Transformer)>) -> JsonStreamWriter {
    declare();
    let dir = stream_writers_dir(case);
    JsonStreamWriter::create(transformers, Some(dir.as_bytes()))
}

fn write(
    case: &str,
    data: Value,
    ty: &Type,
    options: &[(&str, Value)],
    transformers: Vec<(String, Transformer)>,
) -> Result<String> {
    let options = crate::support::options(options);
    writer(case, transformers)
        .write(data, ty, &options)
        .map(|written| written.to_string())
}

/// `assertWritten($json, $data, $type, $options, $transformers)`.
#[track_caller]
fn assert_written(json: &str, data: Value, ty: &Type) {
    assert_written_with(json, data, ty, &[], Vec::new());
}

#[track_caller]
fn assert_written_with(
    json: &str,
    data: Value,
    ty: &Type,
    options: &[(&str, Value)],
    transformers: Vec<(String, Transformer)>,
) {
    let case = format!("written_{:x}", fxhash(json, ty));
    assert_eq!(json, write(&case, data, ty, options, transformers).unwrap());
}

/// A directory name for one assertion.
fn fxhash(json: &str, ty: &Type) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    json.hash(&mut hasher);
    ty.to_string().hash(&mut hasher);
    std::thread::current().name().hash(&mut hasher);
    hasher.finish()
}

#[test]
fn testReturnTraversableAndStringable() {
    let writer = writer("traversable_stringable", Vec::new());
    let written = writer
        .write(Value::Bool(true), &Type::bool(), &PhpArray::new())
        .unwrap();
    assert_eq!(["true".to_owned()].as_slice(), written.chunks());
    assert_eq!(
        "true",
        writer
            .write(Value::Bool(true), &Type::bool(), &PhpArray::new())
            .unwrap()
            .to_string()
    );
}

#[test]
fn testWriteScalar() {
    declare();
    assert_written("null", Value::Null, &Type::null());
    assert_written("true", Value::Bool(true), &Type::bool());
    assert_written(
        "[{\"foo\":1,\"bar\":2},{\"foo\":3}]",
        values(vec![
            array(vec![("foo", Value::Int(1)), ("bar", Value::Int(2))]),
            array(vec![("foo", Value::Int(3))]),
        ]),
        &Type::list(None).unwrap(),
    );
    assert_written(
        "{\"foo\":\"bar\"}",
        php_value::object::StdClass::object(match array(vec![("foo", s("bar"))]) {
            Value::Array(a) => a,
            _ => unreachable!(),
        }),
        &Type::object(),
    );
    assert_written("1", one(), &backed_enum());
}

#[test]
fn testWriteReadableJsonByDefault() {
    assert_written(
        "{\"url\":\"https://symfony.com/école\",\"ratio\":1.0}",
        array(vec![
            ("url", s("https://symfony.com/école")),
            ("ratio", Value::Float(1.0)),
        ]),
        &Type::dict(None).unwrap(),
    );
}

#[test]
fn testWriteReadableDictionaryKeysByDefault() {
    declare();
    assert_written(
        "{\"https://symfony.com/école\":{\"id\":1,\"name\":\"dummy\"}}",
        array(vec![("https://symfony.com/école", dummy("ClassicDummy"))]),
        &dict(object("ClassicDummy")),
    );
}

#[test]
fn testWriteReadablePropertyNamesByDefault() {
    declare();
    assert_written(
        "{\"https://symfony.com/école\":1,\"line\\u2028separator\":2}",
        dummy("DummyWithSpecialCharacterNamedProperties"),
        &object("DummyWithSpecialCharacterNamedProperties"),
    );
}

#[test]
fn testWriteDictionaryWithNumericStringKeys() {
    declare();
    assert_written(
        "{\"0\":{\"id\":1,\"name\":\"dummy\"},\"42\":{\"id\":1,\"name\":\"dummy\"},\"1234\":{\"id\":1,\"name\":\"dummy\"},\"-5\":{\"id\":1,\"name\":\"dummy\"},\"01\":{\"id\":1,\"name\":\"dummy\"}}",
        array(vec![
            ("0", dummy("ClassicDummy")),
            ("42", dummy("ClassicDummy")),
            ("1234", dummy("ClassicDummy")),
            ("-5", dummy("ClassicDummy")),
            ("01", dummy("ClassicDummy")),
        ]),
        &dict(object("ClassicDummy")),
    );
}

#[test]
fn testWriteDictionaryOfScalarsAsObject() {
    let int = || Type::int();
    assert_written(
        "{\"0\":\"a\",\"1\":\"b\"}",
        array(vec![("0", s("a")), ("1", s("b"))]),
        &dict(Type::string()),
    );
    assert_written("{}", values(Vec::new()), &dict(int()));
    assert_written("{}", values(Vec::new()), &nullable(dict(int())));
    assert_written(
        "{\"a\":{},\"b\":{\"0\":1}}",
        array(vec![
            ("a", values(Vec::new())),
            ("b", array(vec![("0", Value::Int(1))])),
        ]),
        &dict(dict(int())),
    );
    assert_written(
        "[{\"a\":1},{},{\"0\":2}]",
        values(vec![
            array(vec![("a", Value::Int(1))]),
            values(Vec::new()),
            array(vec![("0", Value::Int(2))]),
        ]),
        &list(dict(int())),
    );
    assert_written(
        "{}",
        values(Vec::new()),
        &Type::iterable(Some(int()), Some(Type::string())).unwrap(),
    );
    assert_written(
        "[{},{\"a\":1}]",
        values(vec![values(Vec::new()), array(vec![("a", Value::Int(1))])]),
        &Type::iterable(Some(dict(int())), Some(int())).unwrap(),
    );
}

#[test]
fn testWriteDictionaryOfCollectionsOrMixedValues() {
    let a12 = || {
        array(vec![
            ("a", values(vec![Value::Int(1), Value::Int(2)])),
            ("b", values(Vec::new())),
        ])
    };
    assert_written("{\"a\":[1,2],\"b\":[]}", a12(), &dict(list(Type::int())));
    assert_written("{\"a\":[1,2],\"b\":[]}", a12(), &Type::dict(None).unwrap());
    assert_written(
        "[{\"a\":1},[]]",
        values(vec![array(vec![("a", Value::Int(1))]), values(Vec::new())]),
        &list(Type::dict(None).unwrap()),
    );
    assert_written(
        "[{\"a\":1}]",
        values(vec![array(vec![("a", Value::Int(1))])]),
        &Type::array(Some(dict(Type::int())), None, IsList::No).unwrap(),
    );
    assert_written(
        "[[{\"a\":1}]]",
        values(vec![values(vec![array(vec![("a", Value::Int(1))])])]),
        &Type::array(Some(list(dict(Type::int()))), None, IsList::No).unwrap(),
    );
}

#[test]
fn testWrittenEmptyDictionaryCanBeReadFromStream() {
    let stream = symfony_json_streamer::stream::Stream::temp();
    let ty = dict(Type::int());
    for chunk in writer("empty_dictionary_read", Vec::new())
        .write(Value::Array(PhpArray::new()), &ty, &PhpArray::new())
        .unwrap()
    {
        stream.write(chunk.as_bytes());
    }
    stream.rewind();
    let dir = std::env::temp_dir()
        .join("symfony_json_streamer_test")
        .join("json_stream_writer")
        .join("empty_dictionary_read_reader");
    let reader = symfony_json_streamer::JsonStreamReader::create(
        Vec::new(),
        Some(dir.to_string_lossy().as_bytes()),
    );
    assert_eq!(
        Value::Array(PhpArray::new()),
        reader
            .read(
                symfony_json_streamer::json_stream_reader::Input::Stream(&stream),
                &ty,
                &PhpArray::new()
            )
            .unwrap()
    );
}

#[test]
fn testThrowWhenDictionaryKeyCannotBeEncoded() {
    declare();
    let mut data = PhpArray::new();
    data.insert(
        Key::from(php_value::PhpString::from(b"invalid\xB1key".to_vec())),
        dummy("ClassicDummy"),
    );
    let error = write(
        "dictionary_key",
        Value::Array(data),
        &dict(object("ClassicDummy")),
        &[],
        Vec::new(),
    )
    .unwrap_err();
    assert!(error.is_a(NOT_ENCODABLE), "{error}");
    assert!(
        error
            .message()
            .contains("Malformed UTF-8 characters, possibly incorrectly encoded"),
        "{error}"
    );
}

#[test]
fn testWriteUnion() {
    declare();
    assert_written(
        "[1,true,[\"foo\",\"bar\"]]",
        values(vec![
            one(),
            Value::Bool(true),
            values(vec![s("foo"), s("bar")]),
        ]),
        &list(Type::union(vec![backed_enum(), Type::bool(), list(Type::string())]).unwrap()),
    );
    let union = new(&model("DummyWithUnionProperties"), &[]);
    set(&union, "value", one());
    let ty = object("DummyWithUnionProperties");
    assert_written("{\"value\":1}", Value::Object(union.clone()), &ty);
    set(&union, "value", "foo");
    assert_written("{\"value\":\"foo\"}", Value::Object(union.clone()), &ty);
    set(&union, "value", Value::Null);
    assert_written("{}", Value::Object(union), &ty);
}

#[test]
fn testWriteCollection() {
    declare();
    let two = || values(vec![dummy("ClassicDummy"), dummy("ClassicDummy")]);
    let two_array = || match two() {
        Value::Array(a) => a,
        _ => unreachable!(),
    };
    assert_written(
        "{\"0\":{\"id\":1,\"name\":\"dummy\"},\"1\":{\"id\":1,\"name\":\"dummy\"}}",
        two(),
        &Type::array(Some(object("ClassicDummy")), None, IsList::No).unwrap(),
    );
    assert_written(
        "[{\"id\":1,\"name\":\"dummy\"},{\"id\":1,\"name\":\"dummy\"}]",
        two(),
        &list(object("ClassicDummy")),
    );
    assert_written(
        "{\"0\":{\"id\":1,\"name\":\"dummy\"},\"1\":{\"id\":1,\"name\":\"dummy\"}}",
        Traversable::value("ArrayObject", &two_array()),
        &Type::iterable(Some(object("ClassicDummy")), None).unwrap(),
    );
    assert_written(
        "[{\"id\":1,\"name\":\"dummy\"},{\"id\":1,\"name\":\"dummy\"}]",
        Traversable::value("ArrayObject", &two_array()),
        &Type::iterable(Some(object("ClassicDummy")), Some(Type::int())).unwrap(),
    );
}

#[test]
fn testWriteScalarIterable() {
    let string = || Type::string();
    assert_written(
        "[\"foo\",\"bar\"]",
        values(vec![s("foo"), s("bar")]),
        &Type::iterable(Some(string()), None).unwrap(),
    );
    assert_written(
        "[]",
        values(Vec::new()),
        &Type::iterable(Some(string()), None).unwrap(),
    );
    assert_written(
        "{\"a\":\"foo\",\"b\":\"bar\"}",
        array(vec![("a", s("foo")), ("b", s("bar"))]),
        &Type::iterable(Some(string()), None).unwrap(),
    );
    assert_written(
        "{\"0\":\"foo\",\"1\":\"bar\"}",
        Traversable::generator(&[s("foo"), s("bar")]),
        &Type::iterable(Some(string()), None).unwrap(),
    );
    assert_written(
        "[\"foo\",\"bar\"]",
        Traversable::generator(&[s("foo"), s("bar")]),
        &Type::iterable(Some(string()), Some(Type::int())).unwrap(),
    );
    let mut ab = PhpArray::new();
    ab.insert("a", Value::Int(1));
    ab.insert("b", Value::Int(2));
    assert_written(
        "{\"a\":1,\"b\":2}",
        Traversable::value("ArrayIterator", &ab),
        &Type::iterable(Some(Type::int()), Some(string())).unwrap(),
    );
    assert_written(
        "[\"foo\",\"bar\"]",
        Traversable::value("ArrayObject", &PhpArray::list([s("foo"), s("bar")])),
        &Type::collection(
            Type::object_of("ArrayObject"),
            Some(string()),
            Some(Type::int()),
            IsList::No,
        )
        .unwrap(),
    );
    assert_written(
        "[[\"foo\",\"bar\"],[\"baz\"]]",
        values(vec![
            Traversable::generator(&[s("foo"), s("bar")]),
            Traversable::generator(&[s("baz")]),
        ]),
        &list(Type::iterable(Some(string()), Some(Type::int())).unwrap()),
    );
}

#[test]
fn testWriteObjectWithQuotedStreamedNameAndValueTransformerId() {
    declare();
    assert_written_with(
        "{\"it's \\\\' quoted\":1,\"transformed\":\"20\"}",
        dummy("DummyWithQuotes"),
        &object("DummyWithQuotes"),
        &[("scale", Value::Int(1))],
        vec![(
            "double'it".to_owned(),
            property(DoubleIntAndCastToStringValueTransformer),
        )],
    );
}

#[test]
fn testWriteTypeWithUnsupportedCharacters() {
    let ty = Type::array_shape(
        vec![(Key::from("foo*/bar"), Type::int().into())],
        true,
        None,
        None,
    )
    .unwrap();
    assert_written(
        "{\"foo*/bar\":1}",
        array(vec![("foo*/bar", Value::Int(1))]),
        &ty,
    );
}

fn with(class: &str, properties: Vec<(&str, Value)>) -> Value {
    let object = new(&model(class), &[]);
    for (name, value) in properties {
        set(&object, name, value);
    }
    Value::Object(object)
}

#[test]
fn testWriteNestedCollection() {
    declare();
    let with_array = |custom: &str| {
        with(
            "DummyWithArray",
            vec![
                ("dummies", values(vec![dummy("ClassicDummy")])),
                ("customProperty", s(custom)),
            ],
        )
    };
    let (a1, a2) = (with_array("customProperty1"), with_array("customProperty2"));
    assert_written(
        "[{\"dummies\":{\"0\":{\"id\":1,\"name\":\"dummy\"}},\"customProperty\":\"customProperty1\"},{\"dummies\":{\"0\":{\"id\":1,\"name\":\"dummy\"}},\"customProperty\":\"customProperty2\"}]",
        values(vec![a1.clone(), a2.clone()]),
        &list(object("DummyWithArray")),
    );
    let nested_array = |inner: Value, text: &str| {
        with(
            "DummyWithNestedArray",
            vec![
                ("dummies", values(vec![inner])),
                ("stringProperty", s(text)),
            ],
        )
    };
    assert_written(
        "[{\"dummies\":{\"0\":{\"dummies\":{\"0\":{\"id\":1,\"name\":\"dummy\"}},\"customProperty\":\"customProperty1\"}},\"stringProperty\":\"stringProperty1\"},{\"dummies\":{\"0\":{\"dummies\":{\"0\":{\"id\":1,\"name\":\"dummy\"}},\"customProperty\":\"customProperty2\"}},\"stringProperty\":\"stringProperty2\"}]",
        values(vec![
            nested_array(a1, "stringProperty1"),
            nested_array(a2, "stringProperty2"),
        ]),
        &list(object("DummyWithNestedArray")),
    );
    let with_list = |custom: &str| {
        with(
            "DummyWithList",
            vec![
                ("dummies", values(vec![dummy("ClassicDummy")])),
                ("customProperty", s(custom)),
            ],
        )
    };
    let (l1, l2) = (with_list("customProperty1"), with_list("customProperty2"));
    assert_written(
        "[{\"dummies\":[{\"id\":1,\"name\":\"dummy\"}],\"customProperty\":\"customProperty1\"},{\"dummies\":[{\"id\":1,\"name\":\"dummy\"}],\"customProperty\":\"customProperty2\"}]",
        values(vec![l1.clone(), l2.clone()]),
        &list(object("DummyWithList")),
    );
    let nested_list = |inner: Value, text: &str| {
        with(
            "DummyWithNestedList",
            vec![
                ("dummies", values(vec![inner])),
                ("stringProperty", s(text)),
            ],
        )
    };
    assert_written(
        "[{\"dummies\":[{\"dummies\":[{\"id\":1,\"name\":\"dummy\"}],\"customProperty\":\"customProperty1\"}],\"stringProperty\":\"stringProperty1\"},{\"dummies\":[{\"dummies\":[{\"id\":1,\"name\":\"dummy\"}],\"customProperty\":\"customProperty2\"}],\"stringProperty\":\"stringProperty2\"}]",
        values(vec![
            nested_list(l1, "stringProperty1"),
            nested_list(l2, "stringProperty2"),
        ]),
        &list(object("DummyWithNestedList")),
    );
}

#[test]
fn testWriteObject() {
    declare();
    assert_written(
        "{\"id\":10,\"name\":\"dummy name\"}",
        with(
            "ClassicDummy",
            vec![("id", Value::Int(10)), ("name", s("dummy name"))],
        ),
        &object("ClassicDummy"),
    );
}

#[test]
fn testWriteObjectWithStaticProperty() {
    declare();
    assert_written(
        "{\"id\":1}",
        dummy("DummyWithStaticProperty"),
        &object("DummyWithStaticProperty"),
    );
}

#[test]
fn testWriteObjectWithVirtualProperties() {
    declare();
    assert_written(
        "{\"name\":\"Alice\",\"upperName\":\"ALICE\"}",
        dummy("DummyWithVirtualProperties"),
        &object("DummyWithVirtualProperties"),
    );
}

fn named(id: i64, name: &str) -> Value {
    with(
        "DummyWithNameAttributes",
        vec![("id", Value::Int(id)), ("name", s(name))],
    )
}

#[test]
fn testWriteObjectWithGenerics() {
    declare();
    let data = with(
        "DummyWithGenerics",
        vec![("dummies", values(vec![named(10, "dummy name")]))],
    );
    assert_written(
        "{\"dummies\":[{\"id\":10,\"name\":\"dummy name\"}]}",
        data,
        &Type::generic(object("DummyWithGenerics"), vec![object("ClassicDummy")]).unwrap(),
    );
}

#[test]
fn testWriteObjectWithConcreteInheritedGenerics() {
    declare();
    let data = with(
        "DummyWithConcreteInheritedGenerics",
        vec![
            ("extra", Value::Int(1)),
            ("dummies", values(vec![named(10, "dummy name")])),
        ],
    );
    assert_written(
        "{\"extra\":1,\"dummies\":[{\"id\":10,\"name\":\"dummy name\"}]}",
        data,
        &object("DummyWithConcreteInheritedGenerics"),
    );
}

#[test]
fn testWriteObjectWithNestedGenerics() {
    declare();
    let generic =
        |dummies: Vec<Value>| with("DummyWithGenerics", vec![("dummies", values(dummies))]);
    let data = with(
        "DummyWithNestedGenerics",
        vec![
            ("dummies", generic(vec![dummy("ClassicDummy")])),
            (
                "dummiesList",
                values(vec![generic(vec![dummy("ClassicDummy")])]),
            ),
            ("nullableDummies", generic(vec![dummy("ClassicDummy")])),
            (
                "nestedDummies",
                generic(vec![generic(vec![dummy("ClassicDummy")])]),
            ),
            (
                "namedDummies",
                generic(vec![dummy("DummyWithNameAttributes")]),
            ),
        ],
    );
    assert_written(
        "{\"dummies\":{\"dummies\":[{\"id\":1,\"name\":\"dummy\"}]},\"dummiesList\":[{\"dummies\":[{\"id\":1,\"name\":\"dummy\"}]}],\"nullableDummies\":{\"dummies\":[{\"id\":1,\"name\":\"dummy\"}]},\"nestedDummies\":{\"dummies\":[{\"dummies\":[{\"id\":1,\"name\":\"dummy\"}]}]},\"namedDummies\":{\"dummies\":[{\"@id\":1,\"name\":\"dummy\"}]}}",
        data,
        &object("DummyWithNestedGenerics"),
    );
}

#[test]
fn testWriteObjectWithStreamedName() {
    declare();
    assert_written(
        "{\"@id\":10,\"name\":\"dummy name\"}",
        named(10, "dummy name"),
        &object("DummyWithNameAttributes"),
    );
}

#[test]
fn testWriteObjectWithNumericStreamedNames() {
    declare();
    assert_written(
        "{\"0\":1,\"1\":2,\"12\":\"three\"}",
        dummy("DummyWithNumericStreamedNames"),
        &object("DummyWithNumericStreamedNames"),
    );
}

fn value_transformer_dummy() -> Value {
    with(
        "DummyWithValueTransformerAttributes",
        vec![("id", Value::Int(10)), ("active", Value::Bool(true))],
    )
}

#[test]
fn testWriteObjectWithValueTransformer() {
    declare();
    assert_written_with(
        "{\"id\":\"20\",\"active\":\"true\",\"name\":\"dummy\",\"range\":\"10..20\"}",
        value_transformer_dummy(),
        &object("DummyWithValueTransformerAttributes"),
        &[("scale", Value::Int(1))],
        vec![
            (
                transformer_class("BooleanToStringValueTransformer"),
                property(BooleanToStringValueTransformer),
            ),
            (
                transformer_class("DoubleIntAndCastToStringValueTransformer"),
                property(DoubleIntAndCastToStringValueTransformer),
            ),
        ],
    );
}

/// The anonymous transformer of testValueTransformerHasAccessToCurrentObject.
struct CurrentObjectChecking;

impl PropertyValueTransformerInterface for CurrentObjectChecking {
    fn transform(&self, value: &Value, options: &PhpArray) -> Result<Value> {
        let current = options.get(&Key::from("_current_object"));
        assert!(current.is_some(), "_current_object");
        assert!(
            matches!(current, Some(Value::Object(o)) if o.instance_of(&model("DummyWithValueTransformerAttributes")))
        );
        BooleanToStringValueTransformer.transform(value, options)
    }

    fn stream_value_type(&self) -> Type {
        BooleanToStringValueTransformer.stream_value_type()
    }
}

#[test]
fn testValueTransformerHasAccessToCurrentObject() {
    declare();
    assert_written_with(
        "{\"id\":\"20\",\"active\":\"true\",\"name\":\"dummy\",\"range\":\"10..20\"}",
        value_transformer_dummy(),
        &object("DummyWithValueTransformerAttributes"),
        &[("scale", Value::Int(1))],
        vec![
            (
                transformer_class("BooleanToStringValueTransformer"),
                property(CurrentObjectChecking),
            ),
            (
                transformer_class("DoubleIntAndCastToStringValueTransformer"),
                property(DoubleIntAndCastToStringValueTransformer),
            ),
        ],
    );
}

fn height(value: i64, unit: &str) -> Value {
    value_of("ValueObject\\Height", &[Value::Int(value), s(unit)])
}

fn value_of(name: &str, arguments: &[Value]) -> Value {
    value(&fixture(name), arguments)
}

#[test]
fn testWriteObjectWithValueObject() {
    declare();
    let transformers = || {
        vec![(
            fixture("ValueObject\\Height"),
            value_object(HeightValueObjectTransformer),
        )]
    };
    let data = new(&model("DummyWithValueObjects"), &[]);
    set(&data, "height", height(10, "m"));
    set(&data, "nullableHeight", height(10, "dm"));
    set(&data, "unionHeight", height(10, "cm"));
    assert_written_with(
        "{\"height\":\"10 m\",\"nullableHeight\":\"10 dm\",\"unionHeight\":\"10 cm\"}",
        Value::Object(data.clone()),
        &object("DummyWithValueObjects"),
        &[],
        transformers(),
    );
    set(&data, "nullableHeight", Value::Null);
    set(&data, "unionHeight", Value::Int(10));
    assert_written_with(
        "{\"height\":\"10 m\",\"unionHeight\":10}",
        Value::Object(data),
        &object("DummyWithValueObjects"),
        &[],
        transformers(),
    );
}

#[test]
fn testWriteObjectWithPhpDoc() {
    declare();
    let data = with(
        "DummyWithPhpDoc",
        vec![(
            "arrayOfDummies",
            array(vec![("key", dummy("DummyWithNameAttributes"))]),
        )],
    );
    assert_written(
        "{\"arrayOfDummies\":{\"key\":{\"@id\":1,\"name\":\"dummy\"}},\"array\":[]}",
        data,
        &object("DummyWithPhpDoc"),
    );
}

#[test]
fn testWriteObjectWithNullableRepeatedObjects() {
    declare();
    let ty = object("DummyWithNullableRepeatedDummies");
    let data = new(&model("DummyWithNullableRepeatedDummies"), &[]);
    set(&data, "first", dummy("ClassicDummy"));
    set(
        &data,
        "second",
        with("ClassicDummy", vec![("id", Value::Int(2))]),
    );
    assert_written(
        "{\"first\":{\"id\":1,\"name\":\"dummy\"},\"second\":{\"id\":2,\"name\":\"dummy\"}}",
        Value::Object(data.clone()),
        &ty,
    );
    set(&data, "first", Value::Null);
    assert_written_with(
        "{\"first\":null,\"second\":{\"id\":2,\"name\":\"dummy\"}}",
        Value::Object(data.clone()),
        &ty,
        &[("include_null_properties", Value::Bool(true))],
        Vec::new(),
    );
    set(&data, "first", dummy("ClassicDummy"));
    set(&data, "second", Value::Null);
    assert_written(
        "{\"first\":{\"id\":1,\"name\":\"dummy\"}}",
        Value::Object(data),
        &ty,
    );
}

#[test]
fn testWriteObjectWithNullableProperties() {
    declare();
    let ty = object("DummyWithNullableProperties");
    let include = [("include_null_properties", Value::Bool(true))];
    let data = new(&model("DummyWithNullableProperties"), &[]);
    assert_written("{}", Value::Object(data.clone()), &ty);
    set(&data, "name", "name");
    assert_written("{\"name\":\"name\"}", Value::Object(data.clone()), &ty);
    assert_written_with(
        "{\"name\":\"name\",\"enum\":null}",
        Value::Object(data.clone()),
        &ty,
        &include,
        Vec::new(),
    );
    set(&data, "name", Value::Null);
    set(&data, "enum", one());
    assert_written("{\"enum\":1}", Value::Object(data.clone()), &ty);
    assert_written_with(
        "{\"name\":null,\"enum\":1}",
        Value::Object(data),
        &ty,
        &include,
        Vec::new(),
    );
}

#[test]
fn testWriteObjectWithDateTimes() {
    declare();
    let ty = object("DummyWithDateTimes");
    let format = [(DateTimeValueObjectTransformer::FORMAT_KEY, s("Y-m-d"))];
    let data = new(&model("DummyWithDateTimes"), &[]);
    set(
        &data,
        "interface",
        Value::new_object(date("2024-11-20", None)),
    );
    set(
        &data,
        "immutable",
        Value::new_object(date("2025-11-20", None)),
    );
    set(&data, "union", Value::new_object(date("2026-11-20", None)));
    assert_written_with(
        "{\"interface\":\"2024-11-20\",\"immutable\":\"2025-11-20\",\"union\":\"2026-11-20\"}",
        Value::Object(data.clone()),
        &ty,
        &format,
        Vec::new(),
    );
    set(&data, "union", Value::Int(10));
    assert_written_with(
        "{\"interface\":\"2024-11-20\",\"immutable\":\"2025-11-20\",\"union\":10}",
        Value::Object(data),
        &ty,
        &format,
        Vec::new(),
    );
}

#[test]
fn testWriteObjectWithDateIntervals() {
    declare();
    let interval = DateInterval::new(b"P2Y6M1DT12H30M5S").unwrap().unwrap();
    assert_written_with(
        "{\"interval\":\"P2Y6M1DT12H30M5S\"}",
        with(
            "DummyWithDateIntervals",
            vec![("interval", Value::new_object(interval))],
        ),
        &object("DummyWithDateIntervals"),
        &[(
            DateIntervalValueObjectTransformer::FORMAT_KEY,
            s("P%yY%mM%dDT%hH%iM%sS"),
        )],
        Vec::new(),
    );
}

#[test]
fn testWriteObjectWithDateTimeZones() {
    declare();
    let zone = DateTimeZone::new("Asia/Tokyo").unwrap();
    assert_written(
        "{\"timezone\":\"Asia/Tokyo\"}",
        with(
            "DummyWithDateTimeZones",
            vec![("timezone", Value::new_object(zone))],
        ),
        &object("DummyWithDateTimeZones"),
    );
}

#[test]
fn testWriteObjectWithDollarNamedProperties() {
    declare();
    assert_written(
        "{\"$foo\":true,\"{$foo->bar}\":true}",
        dummy("DummyWithDollarNamedProperties"),
        &object("DummyWithDollarNamedProperties"),
    );
}

#[test]
fn testWriteObjectWithSyntheticProperty() {
    declare();
    let writer = JsonStreamWriter::new(
        Arc::new(TransformerMap::default()),
        Arc::new(SyntheticPropertyMetadataLoader),
        stream_writers_dir("synthetic"),
        PhpArray::new(),
    );
    assert_eq!(
        "{\"synthetic\":true}",
        writer
            .write(
                dummy("DummyWithSyntheticProperties"),
                &object("DummyWithSyntheticProperties"),
                &PhpArray::new()
            )
            .unwrap()
            .to_string()
    );
}

#[test]
fn testWriteSelfReferencingWithOtherDummy() {
    declare();
    let inner = with(
        "SelfReferencingDummyWithOtherDummy",
        vec![("otherDummy", dummy("ClassicDummy"))],
    );
    let middle = with(
        "SelfReferencingDummyWithOtherDummy",
        vec![("otherDummy", dummy("ClassicDummy")), ("self", inner)],
    );
    let data = with(
        "DummyWithSelfReferencingDummy",
        vec![
            ("otherDummy", dummy("ClassicDummy")),
            ("selfReferencing", middle),
        ],
    );
    assert_written(
        "{\"otherDummy\":{\"id\":1,\"name\":\"dummy\"},\"selfReferencing\":{\"otherDummy\":{\"id\":1,\"name\":\"dummy\"},\"self\":{\"otherDummy\":{\"id\":1,\"name\":\"dummy\"}}}}",
        data,
        &object("DummyWithSelfReferencingDummy"),
    );
}

#[test]
fn testWriteNestedSelfList() {
    declare();
    let three = |class: &str| values(vec![dummy(class), dummy(class), dummy(class)]);
    assert_written(
        "{\"items\":{\"0\":{\"items\":{}},\"1\":{\"items\":{}},\"2\":{\"items\":{}}}}",
        with(
            "SelfReferencingDummyList",
            vec![("items", three("SelfReferencingDummyList"))],
        ),
        &object("SelfReferencingDummyList"),
    );
    assert_written(
        "{\"dummies\":{\"0\":{\"dummies\":{}},\"1\":{\"dummies\":{}},\"2\":{\"dummies\":{}}}}",
        with(
            "DummyWithNestedListDummies",
            vec![("dummies", three("DummyWithNestedListDummies"))],
        ),
        &object("DummyWithNestedListDummies"),
    );
}

#[test]
fn testWriteNestedSelfDict() {
    declare();
    let three = |class: &str| {
        array(vec![
            ("first", dummy(class)),
            ("second", dummy(class)),
            ("third", dummy(class)),
        ])
    };
    assert_written(
        "{\"items\":{\"first\":{\"items\":{}},\"second\":{\"items\":{}},\"third\":{\"items\":{}}}}",
        with(
            "SelfReferencingDummyDict",
            vec![("items", three("SelfReferencingDummyDict"))],
        ),
        &object("SelfReferencingDummyDict"),
    );
    assert_written(
        "{\"dummies\":{\"first\":{\"dummies\":{}},\"second\":{\"dummies\":{}},\"third\":{\"dummies\":{}}}}",
        with(
            "DummyWithNestedDictDummies",
            vec![("dummies", three("DummyWithNestedDictDummies"))],
        ),
        &object("DummyWithNestedDictDummies"),
    );
}

/// `$dummy->self = $dummy` `levels` times.
fn self_referencing(levels: usize) -> Value {
    declare();
    let mut dummy = self::dummy("SelfReferencingDummy");
    for _ in 0..levels {
        dummy = with("SelfReferencingDummy", vec![("self", dummy)]);
    }
    dummy
}

#[rstest]
#[case::object(object("SelfReferencingDummy"), self_referencing(512))]
#[case::list(list(object("SelfReferencingDummy")), values(vec![self_referencing(511)]))]
#[case::dict(dict(object("SelfReferencingDummy")), array(vec![("k", self_referencing(511))]))]
fn testThrowWhenMaxDepthIsReached(#[case] ty: Type, #[case] data: Value) {
    let case = format!("max_depth_{:x}", fxhash("", &ty));
    let error = write(&case, data, &ty, &[], Vec::new()).unwrap_err();
    assert!(error.is_a(NOT_ENCODABLE), "{error}");
    assert!(
        error.message().contains("Maximum stack depth exceeded"),
        "{error}"
    );
}

#[test]
fn testThrowWhenEncodeError() {
    let error = write(
        "encode_error",
        Value::Float(f64::INFINITY),
        &Type::int(),
        &[],
        Vec::new(),
    )
    .unwrap_err();
    assert!(error.is_a(NOT_ENCODABLE), "{error}");
    let Some(Previous::Json(json)) = error.previous() else {
        panic!("a JsonException: {error}");
    };
    assert_eq!(php_value::json::JsonError::InfOrNan, *json);
    assert_eq!("Inf and NaN cannot be JSON encoded", json.message());
    assert_eq!(
        format!("Cannot encode \"int\" to JSON: {}", json.message()),
        error.message()
    );
}

#[rstest]
#[case::quote("a\"b")]
#[case::interpolation("{$e->getLine()}")]
#[case::slashes("a'b\\c")]
fn testThrowWhenEncodeErrorWithSpecialCharactersInType(#[case] key: &str) {
    let ty = Type::array_shape(
        vec![(Key::from(key), Type::float().into())],
        true,
        None,
        None,
    )
    .unwrap();
    let case = format!("special_{:x}", fxhash(key, &ty));
    let error = write(
        &case,
        array(vec![(key, Value::Float(f64::INFINITY))]),
        &ty,
        &[],
        Vec::new(),
    )
    .unwrap_err();
    assert_eq!(
        format!("Cannot encode \"{ty}\" to JSON: Inf and NaN cannot be JSON encoded"),
        error.message()
    );
}

/// The anonymous `\JsonSerializable` of testPreserveEncodingError.
#[derive(Debug)]
struct ThrowingSerializable(Thrown);

impl PhpObject for ThrowingSerializable {
    fn class(&self) -> &'static str {
        "class@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("JsonSerializable")
    }

    fn json_serialize(&self) -> Option<std::result::Result<Value, Thrown>> {
        Some(Err(self.0.clone()))
    }
}

#[test]
fn testPreserveEncodingError() {
    let exception = Thrown::new("JsonException", "Encoding failed: \"%s\".", 0);
    let data = Value::new_object(ThrowingSerializable(exception.clone()));
    let error = write("preserve", data, &Type::mixed(), &[], Vec::new()).unwrap_err();
    assert!(error.is_a(NOT_ENCODABLE), "{error}");
    assert!(
        matches!(error.previous(), Some(Previous::Thrown(t)) if *t == exception),
        "{error:?}"
    );
    assert_eq!(
        "Cannot encode \"mixed\" to JSON: Encoding failed: \"%s\".",
        error.message()
    );
}

#[test]
fn testCreateStreamWriterFile() {
    let dir = stream_writers_dir("create_file");
    declare();
    let writer = JsonStreamWriter::create(Vec::new(), Some(dir.as_bytes()));
    writer
        .write(Value::Bool(true), &Type::bool(), &PhpArray::new())
        .unwrap();
    assert!(std::path::Path::new(&dir).exists());
    assert_eq!(1, std::fs::read_dir(&dir).unwrap().count());
}
