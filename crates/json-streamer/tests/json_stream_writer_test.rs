//! Port of symfony/json-streamer Tests/JsonStreamWriterTest.php.
//!
//! Each test writes to a directory of its own (upstream's tests share one
//! and run one at a time).
//!
//! Upstream: symfony/json-streamer Tests/JsonStreamWriterTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::value::bcmath::BcNumber;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_json_streamer::exception::Previous;
use php2rs_rustfony_json_streamer::transformer::{
    DateIntervalValueObjectTransformer, DateTimeValueObjectTransformer,
    PropertyValueTransformerInterface, UuidValueObjectTransformer,
};
use php2rs_rustfony_json_streamer::transformers::{Transformer, TransformerMap};
use php2rs_rustfony_json_streamer::{JsonStreamWriter, Result};
use rstest::rstest;
use symfony_php_classes::gmp::Gmp;
use symfony_type_info::{IsList, Type};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Ulid, Uuid};

use crate::bodies::{ARRAY_OF_DICTS_CALLS, COUNTED_CALLS, DICT_CALLS};
use crate::declared::{declare, enum_case, fixture, model, new, set, value};
use crate::fixtures::{
    BooleanToStringValueTransformer, DoubleIntAndCastToStringValueTransformer,
    HeightValueObjectTransformer, SyntheticPropertyMetadataLoader, property, transformer_class,
    value_object,
};
use crate::support::{Traversable, date};
use crate::write::stream_writer_generator_test::{dict, int_keyed, list, nullable, object};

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
        php2rs_compatibility_tools::value::object::StdClass::object(
            match array(vec![("foo", s("bar"))]) {
                Value::Array(a) => a,
                _ => unreachable!(),
            },
        ),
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
        "[{\"a\":1},{}]",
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
    let stream = php2rs_rustfony_json_streamer::stream::Stream::temp();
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
    let reader = php2rs_rustfony_json_streamer::JsonStreamReader::create(
        Vec::new(),
        Some(dir.to_string_lossy().as_bytes()),
    );
    assert_eq!(
        Value::Array(PhpArray::new()),
        reader
            .read(
                php2rs_rustfony_json_streamer::json_stream_reader::Input::Stream(&stream),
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
        Key::from(php2rs_compatibility_tools::value::PhpString::from(
            b"invalid\xB1key".to_vec(),
        )),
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
#[case::self_list(object("SelfReferencingDummyList"), nested_items("SelfReferencingDummyList", 256, |dummy| values(vec![dummy])))]
#[case::self_dict(object("SelfReferencingDummyDict"), nested_items("SelfReferencingDummyDict", 256, |dummy| array(vec![("k", dummy)])))]
#[case::encoded_collection(
    object(WITH_COLLECTIONS),
    with_collections(513, "json_encode() collection")
)]
#[case::container_in_mixed(object(WITH_COLLECTIONS), with_collections(513, "container in mixed"))]
#[case::looped_collection(object(WITH_COLLECTIONS), with_collections(513, "looped collection"))]
#[case::empty_looped_collection(
    object(WITH_COLLECTIONS),
    with_collections(513, "empty looped collection")
)]
#[case::inlined_object(object(WITH_COLLECTIONS), with_collections(513, "inlined object"))]
fn testThrowWhenMaxDepthIsReached(#[case] ty: Type, #[case] data: Value) {
    let case = format!("max_depth_{:x}", fxhash("max_depth", &ty));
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
    assert_eq!(
        php2rs_compatibility_tools::value::json::JsonError::InfOrNan,
        *json
    );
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

/// The files' names hold the format version; the Rust writer never runs a
/// generated file.
#[test]
fn testIgnoreStreamWritersGeneratedByPreviousVersions() {
    declare();
    let dir = stream_writers_dir("previous_versions");
    std::fs::create_dir_all(&dir).unwrap();
    // `hash('xxh128', (string) Type::bool())`
    std::fs::write(
        format!("{dir}/54486c840b3e8281a1edca5cdd0b9a69.json.php"),
        "<?php return static function ($data): \\Traversable { yield \"STALE\"; };",
    )
    .unwrap();
    let written = JsonStreamWriter::create(Vec::new(), Some(dir.as_bytes()))
        .write(Value::Bool(true), &Type::bool(), &PhpArray::new())
        .unwrap();
    assert_eq!("true", written.to_string());
    assert_eq!(2, std::fs::read_dir(&dir).unwrap().count());
}

#[test]
fn testWriteObjectWithMixedNullableProperties() {
    const CLASS: &str = "DummyWithMixedNullableProperties";
    declare();
    let ty = object(CLASS);
    let include = [("include_null_properties", Value::Bool(true))];
    let (first, last) = (s("first"), s("last"));
    for (first, last, json, json_with_nulls) in [
        (
            Value::Null,
            Value::Null,
            "{\"id\":1}",
            "{\"first\":null,\"id\":1,\"last\":null}",
        ),
        (
            first.clone(),
            Value::Null,
            "{\"first\":\"first\",\"id\":1}",
            "{\"first\":\"first\",\"id\":1,\"last\":null}",
        ),
        (
            Value::Null,
            last.clone(),
            "{\"id\":1,\"last\":\"last\"}",
            "{\"first\":null,\"id\":1,\"last\":\"last\"}",
        ),
        (
            first,
            last,
            "{\"first\":\"first\",\"id\":1,\"last\":\"last\"}",
            "{\"first\":\"first\",\"id\":1,\"last\":\"last\"}",
        ),
    ] {
        let data = with(CLASS, vec![("first", first), ("last", last)]);
        assert_written(json, data.clone(), &ty);
        assert_written_with(json_with_nulls, data, &ty, &include, Vec::new());
    }
}

/// `json_encode($data, $flags)`.
fn json_encode(data: &Value, flags: i64) -> String {
    php2rs_compatibility_tools::value::json::encode(data, flags, 512)
        .unwrap()
        .json
        .unwrap()
}

#[test]
fn testWriteInBoundedChunks() {
    declare();
    let dummies: Vec<Value> = (0..10_000)
        .map(|i| with("ClassicDummy", vec![("id", Value::Int(i))]))
        .collect();
    let item_max_length = json_encode(&dummies[dummies.len() - 1], 0).len() + 1;
    let dummies = values(dummies);

    let written = writer("bounded_chunks", Vec::new())
        .write(
            dummies.clone(),
            &list(object("ClassicDummy")),
            &PhpArray::new(),
        )
        .unwrap();
    let chunks = written.chunks();

    assert_eq!(json_encode(&dummies, 0), chunks.concat());
    assert!(chunks.len() < 100, "{}", chunks.len());
    for chunk in &chunks[..chunks.len() - 1] {
        assert!(chunk.len() >= 8192, "{}", chunk.len());
        assert!(chunk.len() < 8192 + item_max_length, "{}", chunk.len());
    }
}

#[test]
fn testWriteRecursiveObjectInBoundedChunks() {
    const CLASS: &str = "SelfReferencingDummyList";
    const JSON_FORCE_OBJECT: i64 = 16;
    declare();
    let mut entries = PhpArray::new();
    for i in 0..10_000 {
        entries.insert(format!("item{i}").as_str(), dummy(CLASS));
    }
    let mut data = with(CLASS, vec![("items", Value::Array(entries))]);
    for _ in 0..3 {
        data = with(
            CLASS,
            vec![("items", array(vec![("a", dummy(CLASS)), ("b", data)]))],
        );
    }

    let written = writer("recursive_bounded_chunks", Vec::new())
        .write(data.clone(), &object(CLASS), &PhpArray::new())
        .unwrap();
    let chunks = written.chunks();

    assert_eq!(json_encode(&data, JSON_FORCE_OBJECT), chunks.concat());
    assert!(chunks.len() < 100, "{}", chunks.len());
    for chunk in &chunks[..chunks.len() - 1] {
        assert!(chunk.len() >= 8192, "{}", chunk.len());
    }
}

#[test]
fn testWriteObjectWithBcMathNumber() {
    declare();
    let number = BcNumber::new(&s("3.14")).unwrap();
    assert_written(
        "{\"number\":\"3.14\"}",
        with(
            "DummyWithBcMathNumber",
            vec![("number", Value::new_object(number))],
        ),
        &object("DummyWithBcMathNumber"),
    );
}

#[test]
fn testWriteObjectWithGmpNumber() {
    declare();
    let gmp = Gmp::new(&s("99999999999999999999")).unwrap();
    assert_written(
        "{\"gmp\":\"99999999999999999999\"}",
        with("DummyWithGmpNumber", vec![("gmp", Value::new_object(gmp))]),
        &object("DummyWithGmpNumber"),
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

fn dummy_with_uids() -> Value {
    let properties = uids().map(|(name, uid)| (name, UidValue::value(uid)));
    with("DummyWithUids", properties.to_vec())
}

#[test]
fn testWriteObjectWithUids() {
    declare();
    assert_written(
        "{\"uuid\":\"a7613e0a-5986-4f29-b3f8-3b6f8e5e6b40\",\"uuidV7\":\"018f7a5e-3c1e-7a4e-8b1a-2c3d4e5f6a7b\",\"ulid\":\"01ARZ3NDEKTSV4RRFFQ69G5FAV\"}",
        dummy_with_uids(),
        &object("DummyWithUids"),
    );
}

#[test]
fn testWriteObjectWithUidsUsingFormat() {
    declare();
    let entries =
        uids().map(|(name, uid)| format!("\"{name}\":\"{}\"", uid.as_abstract().to_base32()));
    assert_written_with(
        &format!("{{{}}}", entries.join(",")),
        dummy_with_uids(),
        &object("DummyWithUids"),
        &[(
            UuidValueObjectTransformer::FORMAT_KEY,
            s(UuidValueObjectTransformer::FORMAT_BASE32),
        )],
        Vec::new(),
    );
}

const WITH_COLLECTIONS: &str = "SelfReferencingDummyWithCollections";

/// `$items` holds the dummy of the level below, `levels` times.
fn nested_items(class: &str, levels: usize, items: fn(Value) -> Value) -> Value {
    declare();
    (0..levels).fold(dummy(class), |dummy, _| {
        with(class, vec![("items", items(dummy))])
    })
}

/// `selfReferencingDummyWithCollectionsChain($length, $fillInnermost)`.
fn with_collections_chain(length: usize, property: &str, value: Value) -> Value {
    (1..length).fold(
        with(WITH_COLLECTIONS, vec![(property, value)]),
        |dummy, _| with(WITH_COLLECTIONS, vec![("self", dummy)]),
    )
}

/// `selfReferencingDummiesWithCollections($depth)`: the dummy of one row.
fn with_collections(depth: usize, row: &str) -> Value {
    declare();
    let k1 = || array(vec![("k", Value::Int(1))]);
    match row {
        "json_encode() collection" => {
            let dict = (0..256).fold(Value::Int(1), |dict, _| array(vec![("k", dict)]));
            with_collections_chain(depth - 256, "dict", dict)
        }
        "container in mixed" => {
            with_collections_chain(depth - 1, "mixed", values(vec![Value::Int(1)]))
        }
        "looped collection" => with_collections_chain(depth - 2, "listOfDicts", values(vec![k1()])),
        "empty looped collection" => {
            with_collections_chain(depth - 1, "listOfDicts", values(vec![]))
        }
        "inlined object" => with_collections_chain(
            depth - 3,
            "listsOfObjects",
            values(vec![values(vec![dummy("ClassicDummy")])]),
        ),
        "scalar in mixed" => with_collections_chain(depth, "mixed", Value::Int(1)),
        other => panic!("no row {other}"),
    }
}

#[rstest]
#[case::encoded_collection("json_encode() collection")]
#[case::container_in_mixed("container in mixed")]
#[case::looped_collection("looped collection")]
#[case::empty_looped_collection("empty looped collection")]
#[case::inlined_object("inlined object")]
#[case::scalar_in_mixed("scalar in mixed")]
fn testWriteSelfReferencingDummyWithCollectionsAtMaxDepth(#[case] row: &str) {
    let json = write(
        &format!("at_max_depth_{}", row.replace([' ', '(', ')'], "_")),
        with_collections(512, row),
        &object(WITH_COLLECTIONS),
        &[],
        Vec::new(),
    )
    .unwrap();
    let mut depth = 0;
    let mut max_depth = 0;
    for byte in json.bytes() {
        match byte {
            b'{' | b'[' => {
                depth += 1;
                max_depth = max_depth.max(depth);
            }
            b'}' | b']' => depth -= 1,
            _ => {}
        }
    }
    assert_eq!(512, max_depth);
}

#[test]
fn testWriteNestedSelfListAtMaxDepth() {
    assert_written(
        &format!(
            "{}{{\"items\":{{}}}}{}",
            "{\"items\":{\"0\":".repeat(255),
            "}}".repeat(255)
        ),
        nested_items("SelfReferencingDummyList", 255, |dummy| values(vec![dummy])),
        &object("SelfReferencingDummyList"),
    );
}

#[test]
fn testCreateUsesADirectorySpecificToTheInstallationByDefault() {
    let dir = default_dir("write");
    let _ = std::fs::remove_dir_all(&dir);
    JsonStreamWriter::create(Vec::new(), None)
        .write(Value::Int(1), &Type::int(), &PhpArray::new())
        .unwrap();
    let written = std::fs::read_dir(&dir).unwrap().count();
    let _ = std::fs::remove_dir_all(&dir);
    assert_ne!(0, written);
}

/// `sys_get_temp_dir().'/json_streamer_'.hash('xxh128', $installation)`,
/// and the directory `name` in it. The installation is the folder of this
/// test program.
pub(crate) fn default_dir(name: &str) -> std::path::PathBuf {
    let program = std::env::current_exe().unwrap();
    let installation =
        php2rs_compatibility_tools::value::path::from_path(program.parent().unwrap());
    std::env::temp_dir()
        .join(format!(
            "json_streamer_{:032x}",
            twox_hash::XxHash3_128::oneshot(&installation)
        ))
        .join(name)
}

/// `[$key => $value, ...]` with int keys.
fn int_array(entries: Vec<(i64, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::Int(key), value);
    }
    Value::Array(array)
}

/// `new $class($array)`, a `\Traversable` of PHP itself.
fn traversable(class: &'static str, array: &Value) -> Value {
    let Value::Array(array) = array else {
        panic!("an array: {array:?}");
    };
    Traversable::value(class, array)
}

fn any_dict() -> Type {
    Type::dict(None).unwrap()
}

fn any_array(value: Type) -> Type {
    Type::array(Some(value), None, IsList::No).unwrap()
}

fn union(types: Vec<Type>) -> Type {
    Type::union(types).unwrap()
}

fn empty() -> Value {
    values(vec![])
}

fn one_dummy() -> Value {
    values(vec![dummy("ClassicDummy")])
}

const DUMMY: &str = "{\"id\":1,\"name\":\"dummy\"}";
const RENAMED: &str = "{\"@id\":1,\"name\":\"dummy\"}";

#[test]
fn testWriteEmptyOrNumericKeyedDictionaryOfCollectionsOrMixedValuesAsObject() {
    let ints = || list(Type::int());
    let l1 = || values(vec![Value::Int(1)]);
    assert_written("{}", empty(), &dict(ints()));
    assert_written(
        "{\"0\":[1],\"1\":[]}",
        values(vec![l1(), empty()]),
        &dict(ints()),
    );
    assert_written("{}", empty(), &any_dict());
    assert_written(
        "{\"0\":1,\"1\":[2]}",
        values(vec![Value::Int(1), values(vec![Value::Int(2)])]),
        &any_dict(),
    );
    assert_written(
        "{\"a\":{},\"b\":{\"0\":[1]}}",
        array(vec![("a", empty()), ("b", values(vec![l1()]))]),
        &dict(dict(ints())),
    );
    assert_written("{}", empty(), &nullable(dict(ints())));
    assert_written("{}", empty(), &union(vec![any_dict(), Type::string()]));
    assert_written(
        "[{},null,{\"0\":1}]",
        values(vec![empty(), Value::Null, l1()]),
        &list(nullable(any_dict())),
    );
    assert_written(
        "{}",
        empty(),
        &Type::iterable(Some(ints()), Some(Type::string())).unwrap(),
    );
    assert_written(
        "{\"\\u0000a\":1}",
        array(vec![("\0a", Value::Int(1))]),
        &any_dict(),
    );
}

#[test]
fn testWriteEmptyOrNumericKeyedDictionaryInArrayAsObject() {
    let ints = || dict(Type::int());
    let l1 = || values(vec![Value::Int(1)]);
    let nested = || values(vec![empty()]);
    let iterable = || Type::iterable(Some(ints()), None).unwrap();
    assert_written("[{}]", nested(), &any_array(any_dict()));
    assert_written("[{}]", nested(), &nullable(any_array(any_dict())));
    assert_written(
        "{\"a\":{}}",
        array(vec![("a", empty())]),
        &any_array(ints()),
    );
    assert_written(
        "[{\"0\":1},{}]",
        values(vec![l1(), empty()]),
        &any_array(ints()),
    );
    assert_written(
        "{\"1\":{},\"a\":{\"0\":[1]}}",
        array(vec![("1", empty()), ("a", values(vec![l1()]))]),
        &any_array(dict(list(Type::int()))),
    );
    assert_written(
        "[[{}]]",
        values(vec![nested()]),
        &any_array(any_array(any_dict())),
    );
    assert_written(
        "[[{}]]",
        values(vec![nested()]),
        &any_array(list(any_dict())),
    );
    assert_written(
        "[{},1]",
        values(vec![empty(), Value::Int(1)]),
        &any_array(union(vec![ints(), Type::int()])),
    );
    assert_written("[{}]", nested(), &iterable());
    assert_written(
        "{\"0\":{}}",
        traversable("ArrayObject", &nested()),
        &iterable(),
    );
    assert_written("[]", empty(), &any_array(any_dict()));
}

#[test]
fn testWriteUnionOfListAndDictionaryOfMixedValues() {
    let ints = || list(Type::int());
    let l12 = || values(vec![Value::Int(1), Value::Int(2)]);
    assert_written("[1,2]", l12(), &union(vec![ints(), any_dict()]));
    assert_written(
        "{\"a\":1}",
        array(vec![("a", Value::Int(1))]),
        &union(vec![ints(), any_dict()]),
    );
    assert_written("[1,2]", l12(), &nullable(union(vec![ints(), dict(ints())])));
    assert_written("[1,2]", l12(), &union(vec![ints(), dict(list(any_dict()))]));
}

/// The JSON of a fixture that counts the calls of its value transformers,
/// and that count.
#[track_caller]
fn assert_written_once(json: &str, class: &str, calls: &AtomicUsize, expected_calls: usize) {
    declare();
    calls.store(0, Ordering::Relaxed);
    assert_written(json, dummy(class), &object(class));
    assert_eq!(expected_calls, calls.load(Ordering::Relaxed));
}

#[test]
fn testWriteDictionaryOfMixedValuesFromValueTransformerOnce() {
    assert_written_once(
        "{\"id\":{\"0\":1}}",
        "DummyWithDictValueTransformer",
        &DICT_CALLS,
        1,
    );
}

#[test]
fn testWriteValueTransformerResultsOnce() {
    assert_written_once(
        "{\"nullable\":1,\"object\":{\"id\":1,\"name\":\"dummy\"},\"union\":1,\"child\":{\"id\":1},\"iterable\":[1]}",
        "DummyWithCountedValueTransformers",
        &COUNTED_CALLS,
        6,
    );
}

#[test]
fn testWriteArrayOfDictionariesFromValueTransformerOnce() {
    assert_written_once(
        "{\"id\":[{\"0\":1}]}",
        "DummyWithArrayOfDictsValueTransformer",
        &ARRAY_OF_DICTS_CALLS,
        1,
    );
}

#[test]
fn testWriteUnionOfListAndDict() {
    declare();
    let classic = || object("ClassicDummy");
    let in_list = format!("[{DUMMY}]");
    let in_dict = format!("{{\"a\":{DUMMY}}}");
    let a = || array(vec![("a", dummy("ClassicDummy"))]);

    let ty = union(vec![list(classic()), dict(classic())]);
    assert_written(&in_list, one_dummy(), &ty);
    assert_written(&in_dict, a(), &ty);
    assert_written("[]", empty(), &ty);
    assert_written(
        &in_list,
        one_dummy(),
        &nullable(union(vec![list(classic()), dict(Type::int())])),
    );

    let ty = union(vec![int_keyed(classic()), dict(classic())]);
    assert_written(&in_list, one_dummy(), &ty);
    assert_written(&in_dict, a(), &ty);

    assert_written(
        &in_list,
        int_array(vec![(1, dummy("ClassicDummy"))]),
        &nullable(union(vec![list(classic()), list(Type::int())])),
    );
}

#[test]
fn testWriteUnionOfClassAndSubclass() {
    declare();
    let ty = union(vec![
        object("ClassicDummy"),
        object("ClassicDummyChild"),
        Type::int(),
    ]);
    assert_written(
        "{\"child\":true,\"id\":1,\"name\":\"dummy\"}",
        dummy("ClassicDummyChild"),
        &ty,
    );
    assert_written(DUMMY, dummy("ClassicDummy"), &ty);
    assert_written("1", Value::Int(1), &ty);
}

#[test]
fn testWriteUnionOfInterfaceAndImplementations() {
    declare();
    let class = fixture("Enum\\DummyBackedEnumWithInterface");
    let ty = union(vec![
        object("DummyInterface"),
        object("ClassicDummyChild"),
        Type::enum_of(&class, None).unwrap(),
    ]);
    assert_written(
        "{\"child\":true,\"id\":1,\"name\":\"dummy\"}",
        dummy("ClassicDummyChild"),
        &ty,
    );
    assert_written("\"one\"", enum_case(&class, "ONE"), &ty);
}

/// `Type::generic(Type::object(DummyWithGenerics::class), $type)`.
fn boxed_type(ty: Type) -> Type {
    Type::generic(object("DummyWithGenerics"), vec![ty]).unwrap()
}

fn boxed(items: Vec<Value>) -> Value {
    with("DummyWithGenerics", vec![("dummies", values(items))])
}

fn boxed_json(items: &str) -> String {
    format!("{{\"dummies\":[{items}]}}")
}

#[test]
#[expect(clippy::too_many_lines, reason = "the rows of one data provider")]
fn testWriteUnionOfTypesThatCannotBeToldApart() {
    declare();
    let classic = || object("ClassicDummy");
    let renamed = || object("DummyWithNameAttributes");
    let classic_dummy = || dummy("ClassicDummy");
    let renamed_dummy = || dummy("DummyWithNameAttributes");
    let one = || Value::Int(1);
    let both = |a: Type, b: Type| union(vec![boxed_type(a), boxed_type(b)]);
    let one_and_dummy = format!("[1,{DUMMY}]");

    let ty = both(classic(), renamed());
    assert_written(&boxed_json(DUMMY), boxed(vec![classic_dummy()]), &ty);
    assert_written(&boxed_json(RENAMED), boxed(vec![renamed_dummy()]), &ty);
    assert_written(
        &boxed_json(&format!("{DUMMY},{RENAMED}")),
        boxed(vec![classic_dummy(), renamed_dummy()]),
        &ty,
    );
    assert_written("null", Value::Null, &nullable(ty));

    assert_written(
        &boxed_json(&boxed_json(RENAMED)),
        boxed(vec![boxed(vec![renamed_dummy()])]),
        &both(boxed_type(classic()), boxed_type(renamed())),
    );

    let rows = [
        ("1,\"a\"", vec![one(), s("a")], Type::int(), Type::string()),
        (
            "true",
            vec![Value::Bool(true)],
            Type::true_type(),
            Type::false_type(),
        ),
        (
            "false",
            vec![Value::Bool(false)],
            Type::bool(),
            Type::true_type(),
        ),
        ("1", vec![one()], Type::never(), Type::int()),
        ("1", vec![one()], Type::void(), Type::int()),
        (DUMMY, vec![classic_dummy()], Type::object(), classic()),
        ("[]", vec![empty()], list(Type::int()), dict(Type::int())),
    ];
    for (json, items, a, b) in rows {
        assert_written(&boxed_json(json), boxed(items), &both(a, b));
    }

    let inherited = with(
        "DummyWithInheritedGenerics",
        vec![
            ("extra", s("a")),
            ("dummies", values(vec![renamed_dummy()])),
        ],
    );
    let generic =
        |a: Type, b: Type| Type::generic(object("DummyWithInheritedGenerics"), vec![a, b]).unwrap();
    assert_written(
        &format!("{{\"extra\":\"a\",\"dummies\":[{RENAMED}]}}"),
        inherited,
        &union(vec![
            generic(Type::int(), classic()),
            generic(Type::string(), renamed()),
        ]),
    );

    assert_written(
        "[true,false]",
        values(vec![Value::Bool(true), Value::Bool(false)]),
        &union(vec![list(Type::true_type()), list(Type::false_type())]),
    );
    assert_written(
        &format!("[{DUMMY}]"),
        one_dummy(),
        &union(vec![list(Type::object()), list(classic())]),
    );
    let mixed = || values(vec![one(), classic_dummy()]);
    let iterable = |ty: Type| Type::iterable(Some(ty), Some(Type::int())).unwrap();
    assert_written(
        &one_and_dummy,
        traversable("ArrayIterator", &mixed()),
        &union(vec![iterable(classic()), iterable(Type::int())]),
    );

    assert_written(
        &one_and_dummy,
        mixed(),
        &union(vec![list(classic()), list(Type::int())]),
    );

    let ab = || array(vec![("a", one()), ("b", classic_dummy())]);
    let ab_json = format!("{{\"a\":1,\"b\":{DUMMY}}}");
    let ty = union(vec![dict(classic()), dict(Type::int())]);
    assert_written(&ab_json, ab(), &ty);
    assert_written("{}", empty(), &ty);

    let ty = union(vec![list(classic()), int_keyed(renamed())]);
    assert_written(&format!("[{DUMMY}]"), one_dummy(), &ty);
    assert_written(&format!("[{RENAMED}]"), values(vec![renamed_dummy()]), &ty);
    assert_written(
        &format!("{{\"3\":{RENAMED}}}"),
        int_array(vec![(3, renamed_dummy())]),
        &ty,
    );

    let ty = union(vec![
        list(classic()),
        list(Type::int()),
        dict(classic()),
        dict(Type::int()),
    ]);
    assert_written(&one_and_dummy, mixed(), &ty);
    assert_written(&ab_json, ab(), &ty);
}

#[test]
fn testWriteIntKeyedArrayThatIsNotListAsObject() {
    declare();
    let classic = || object("ClassicDummy");
    let at3 = || int_array(vec![(3, dummy("ClassicDummy"))]);
    let in_list = format!("[{DUMMY}]");
    let in_object = format!("{{\"3\":{DUMMY}}}");

    let ty = int_keyed(classic());
    assert_written(&in_object, at3(), &ty);
    assert_written(&in_list, one_dummy(), &ty);
    assert_written("[]", empty(), &ty);
    assert_written(&in_list, traversable("ArrayObject", &at3()), &ty);
    assert_written(&in_object, at3(), &nullable(ty.clone()));
    assert_written(
        "{\"3\":{\"a\":1}}",
        int_array(vec![(3, array(vec![("a", Value::Int(1))]))]),
        &int_keyed(dict(Type::int())),
    );
    assert_written(
        "{\"3\":1}",
        int_array(vec![(3, Value::Int(1))]),
        &int_keyed(union(vec![Type::int(), classic()])),
    );
    assert_written(
        &format!("{{\"1\":{in_object}}}"),
        int_array(vec![(1, at3())]),
        &int_keyed(ty.clone()),
    );

    let ty = union(vec![ty, dict(classic())]);
    assert_written(&in_object, at3(), &ty);
    assert_written(&in_list, one_dummy(), &ty);

    let ty = Type::iterable(Some(classic()), Some(Type::int())).unwrap();
    assert_written(&in_object, at3(), &ty);
    assert_written(&in_list, traversable("ArrayObject", &at3()), &ty);

    assert_written(&in_list, at3(), &list(classic()));
}

#[test]
fn testWriteSelfReferencingObjectWithConsecutiveContainerValues() {
    declare();
    let level = |mixed: i64, other: i64| {
        vec![
            ("mixed", values(vec![Value::Int(mixed)])),
            ("otherMixed", array(vec![("k", Value::Int(other))])),
        ]
    };
    let mut properties = level(1, 2);
    properties.push(("self", with(WITH_COLLECTIONS, level(3, 4))));
    assert_written(
        "{\"self\":{\"mixed\":[3],\"otherMixed\":{\"k\":4}},\"mixed\":[1],\"otherMixed\":{\"k\":2}}",
        with(WITH_COLLECTIONS, properties),
        &object(WITH_COLLECTIONS),
    );
}

#[rstest]
#[case::property("DummyWithUnresolvableType")]
#[case::generics("DummyWithInvalidGenerics")]
#[case::value_transformer("DummyWithUnresolvableValueTransformerType")]
#[case::type_alias_import("DummyWithInvalidTypeAliasImport")]
fn testThrowWhenTypesCannotBeResolvedOnWrite(#[case] class: &str) {
    declare();
    let error = write(
        &format!("unresolvable_{class}"),
        dummy(class),
        &object(class),
        &[],
        Vec::new(),
    )
    .unwrap_err();
    assert!(error.is_a(EXCEPTION_INTERFACE), "{error}");
    assert!(
        error.message().contains(&unresolvable_message(class)),
        "{error}"
    );
}

pub(crate) const EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\ExceptionInterface";

/// `throwWhenTypesCannotBeResolvedDataProvider()`: the message of a class.
pub(crate) fn unresolvable_message(class: &str) -> String {
    match class {
        "DummyWithInvalidGenerics" => format!(
            "but 0 templates are defined in \"{}\"",
            model("ClassicDummy")
        ),
        "DummyWithInvalidTypeAliasImport" => "\"T\" type is not supported.".to_owned(),
        _ => format!("\"{}::$value\"", model(class)),
    }
}
