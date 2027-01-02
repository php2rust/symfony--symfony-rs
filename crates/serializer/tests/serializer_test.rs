//! SerializerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/SerializerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject, StdClass};
use php2rs_compatibility_tools::value::reflection::{ClassInfo, Visibility, engine};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_serializer::encoder::csv_encoder::{AS_COLLECTION_KEY, CsvEncoder};
use php2rs_rustfony_serializer::encoder::xml_encoder::XmlEncoder;
use php2rs_rustfony_serializer::encoder::{JsonDecode, JsonEncoder};
use php2rs_rustfony_serializer::mapping::factory::{
    ClassMetadataFactory, ClassMetadataFactoryInterface,
};
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::mapping::{
    ClassDiscriminatorFromClassMetadata, ClassDiscriminatorMapping,
    ClassDiscriminatorResolverInterface, ClassMetadata,
};
use php2rs_rustfony_serializer::name_converter::{
    MetadataAwareNameConverter, NameConverterInterface,
};
use php2rs_rustfony_serializer::normalizer::abstract_normalizer::ALLOW_EXTRA_ATTRIBUTES;
use php2rs_rustfony_serializer::normalizer::abstract_object_normalizer::{
    EXCLUDE_FROM_CACHE_KEY, PRESERVE_EMPTY_OBJECTS,
};
use php2rs_rustfony_serializer::normalizer::date_time_normalizer::FORMAT_KEY;
use php2rs_rustfony_serializer::normalizer::unwrapping_denormalizer::UNWRAP_PATH;
use php2rs_rustfony_serializer::normalizer::{
    ArrayDenormalizer, BackedEnumNormalizer, COLLECT_DENORMALIZATION_ERRORS,
    COLLECT_EXTRA_ATTRIBUTES_ERRORS, CustomNormalizer, DataUriNormalizer, DateTimeNormalizer,
    DateTimeZoneNormalizer, DenormalizerAwareInterface, DenormalizerInterface,
    GetSetMethodNormalizer, GetSetMethodNormalizerArgs, NormalizerAwareInterface,
    NormalizerInterface, ObjectNormalizer, ObjectNormalizerArgs, PropertyNormalizer,
    PropertyNormalizerArgs, SupportedTypes, SupportedTypesInterface, UidNormalizer,
    UnwrappingDenormalizer,
};
use php2rs_rustfony_serializer::php::attribute::ClassAttributes;
use php2rs_rustfony_serializer::serializer::EMPTY_ARRAY_AS_OBJECT;
use php2rs_rustfony_serializer::{
    ClassOrObject, Component, Context, Error, Link, Result, Serializer, SerializerComponent,
    SerializerInterface,
};
use rstest::rstest;
use symfony_property_access::PropertyAccessor;
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};

use crate::declared::bodies::{CONSTRUCTED, NESTED_UNION_INSTANCES};
use crate::declared::{self, assert_equals};
use crate::fixtures::{self, generator};
use crate::normalizer::support::expect_error;

/// `Tests\$name::class`, a class the test file declares.
fn local(name: &str) -> String {
    declared::class(name)
}

fn json() -> Component {
    Arc::new(JsonEncoder::default())
}

fn object_normalizer(args: ObjectNormalizerArgs) -> Component {
    declared::declare();
    Arc::new(ObjectNormalizer::new(args).unwrap())
}

fn get_set_normalizer() -> Component {
    declared::declare();
    Arc::new(GetSetMethodNormalizer::new(GetSetMethodNormalizerArgs::default()).unwrap())
}

fn property_normalizer() -> Component {
    declared::declare();
    Arc::new(PropertyNormalizer::new(PropertyNormalizerArgs::default()).unwrap())
}

fn new_serializer(normalizers: Vec<Component>, encoders: Vec<Component>) -> Arc<Serializer> {
    declared::declare();
    Serializer::new(normalizers, encoders, PhpArray::new()).unwrap()
}

fn write(object: &Object, name: &str, value: Value) {
    engine::write_property(object, name, value).unwrap();
}

fn ctx() -> Context {
    PhpArray::new()
}

fn json_encode(value: &Value) -> Value {
    Value::from(
        php2rs_compatibility_tools::value::json::encode(value, 0, 512)
            .unwrap()
            .json
            .unwrap_or_default(),
    )
}

/// `Model::fromArray($array)`.
fn model_from_array(array: &PhpArray) -> Value {
    let model = declared::new(&local("Model"), &[]);
    if let Some(title) = array.get(&"title".into()).filter(|v| !v.is_null()) {
        declared::call(&model, "setTitle", std::slice::from_ref(title));
    }
    if let Some(numbers) = array.get(&"numbers".into()).filter(|v| !v.is_null()) {
        declared::call(&model, "setNumbers", std::slice::from_ref(numbers));
    }
    Value::Object(model)
}

fn model_data() -> PhpArray {
    php_array!["title" => "foo", "numbers" => php_array![5, 3]]
}

fn serialize(serializer: &Serializer, data: &Value, format: &str, context: &Context) -> String {
    serializer
        .serialize(data, format, context)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

type SupportsNormalization = dyn Fn(&Value) -> bool + Send + Sync;
type SupportsDenormalization = dyn Fn(&Value, &str) -> bool + Send + Sync;

/// `createStub()` / `createMock()` of the normalizer interfaces: each
/// method answers what the test configured, and counts its calls.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "which interfaces a PHPUnit mock implements"
)]
struct Stub {
    class: &'static str,
    normalizer: bool,
    denormalizer: bool,
    supported_types: SupportedTypes,
    supports_normalization: Option<Box<SupportsNormalization>>,
    normalized: Value,
    supports_denormalization: Option<Box<SupportsDenormalization>>,
    denormalized: Value,
    get_supported_types_calls: AtomicUsize,
    supports_normalization_calls: AtomicUsize,
    normalize_calls: AtomicUsize,
    supports_denormalization_calls: AtomicUsize,
    denormalize_calls: AtomicUsize,
    set_normalizer_calls: AtomicUsize,
    set_denormalizer_calls: AtomicUsize,
}

impl std::fmt::Debug for Stub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stub")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl Stub {
    fn normalizer() -> Self {
        Self {
            class: "MockObject_NormalizerInterface",
            normalizer: true,
            ..Self::default()
        }
    }

    fn denormalizer() -> Self {
        Self {
            class: "MockObject_DenormalizerInterface",
            denormalizer: true,
            ..Self::default()
        }
    }

    fn calls(counter: &AtomicUsize) -> usize {
        counter.load(Ordering::SeqCst)
    }
}

impl SupportedTypesInterface for Stub {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        self.get_supported_types_calls
            .fetch_add(1, Ordering::SeqCst);
        self.supported_types.clone()
    }
}

impl NormalizerInterface for Stub {
    fn normalize(&self, _: &Value, _: Option<&str>, _: &Context) -> Result<Value> {
        self.normalize_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.normalized.clone())
    }

    fn supports_normalization(&self, data: &Value, _: Option<&str>, _: &Context) -> Result<bool> {
        self.supports_normalization_calls
            .fetch_add(1, Ordering::SeqCst);
        Ok(self
            .supports_normalization
            .as_ref()
            .is_some_and(|f| f(data)))
    }
}

impl DenormalizerInterface for Stub {
    fn denormalize(&self, _: Value, _: &str, _: Option<&str>, _: &Context) -> Result<Value> {
        self.denormalize_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.denormalized.clone())
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        self.supports_denormalization_calls
            .fetch_add(1, Ordering::SeqCst);
        Ok(self
            .supports_denormalization
            .as_ref()
            .is_some_and(|f| f(data, ty)))
    }
}

impl NormalizerAwareInterface for Stub {
    fn set_normalizer(&self, _: Link) {
        self.set_normalizer_calls.fetch_add(1, Ordering::SeqCst);
    }
}

impl DenormalizerAwareInterface for Stub {
    fn set_denormalizer(&self, _: Link) {
        self.set_denormalizer_calls.fetch_add(1, Ordering::SeqCst);
    }
}

impl SerializerComponent for Stub {
    fn debug_type(&self) -> String {
        self.class.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        self.normalizer.then_some(self as &dyn NormalizerInterface)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        self.denormalizer
            .then_some(self as &dyn DenormalizerInterface)
    }

    fn as_normalizer_aware(&self) -> Option<&dyn NormalizerAwareInterface> {
        (self.class == "MockObject_NormalizerAwareNormalizer")
            .then_some(self as &dyn NormalizerAwareInterface)
    }

    fn as_denormalizer_aware(&self) -> Option<&dyn DenormalizerAwareInterface> {
        (self.class == "MockObject_DenormalizerAwareDenormalizer")
            .then_some(self as &dyn DenormalizerAwareInterface)
    }
}

/// `new \stdClass()` passed where a component is expected.
#[derive(Debug)]
struct NotAComponent;

impl SerializerComponent for NotAComponent {
    fn debug_type(&self) -> String {
        "stdClass".to_owned()
    }
}

/// `Tests/Normalizer/TestNormalizer.php`.
#[derive(Debug)]
struct TestNormalizer;

impl SupportedTypesInterface for TestNormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![("*".to_owned(), Some(false))]
    }
}

impl NormalizerInterface for TestNormalizer {
    fn normalize(&self, _: &Value, _: Option<&str>, _: &Context) -> Result<Value> {
        Ok(Value::Null)
    }

    fn supports_normalization(&self, _: &Value, _: Option<&str>, _: &Context) -> Result<bool> {
        Ok(true)
    }
}

impl SerializerComponent for TestNormalizer {
    fn debug_type(&self) -> String {
        declared::class("Normalizer\\TestNormalizer")
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

/// `Tests/Normalizer/TestDenormalizer.php`.
#[derive(Debug)]
struct TestDenormalizer;

impl SupportedTypesInterface for TestDenormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![("*".to_owned(), Some(false))]
    }
}

impl DenormalizerInterface for TestDenormalizer {
    fn denormalize(&self, _: Value, _: &str, _: Option<&str>, _: &Context) -> Result<Value> {
        Ok(Value::Null)
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        _: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        Ok(true)
    }
}

impl SerializerComponent for TestDenormalizer {
    fn debug_type(&self) -> String {
        declared::class("Normalizer\\TestDenormalizer")
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

#[test]
fn testItThrowsExceptionOnInvalidNormalizer() {
    expect_error(
        Serializer::new(vec![Arc::new(NotAComponent)], Vec::new(), PhpArray::new()),
        "InvalidArgumentException",
        Some(
            "The class \"stdClass\" neither implements \"Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface\" nor \"Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface\".",
        ),
    );
}

#[test]
fn testItThrowsExceptionOnInvalidEncoder() {
    expect_error(
        Serializer::new(Vec::new(), vec![Arc::new(NotAComponent)], PhpArray::new()),
        "InvalidArgumentException",
        Some(
            "The class \"stdClass\" neither implements \"Symfony\\Component\\Serializer\\Encoder\\EncoderInterface\" nor \"Symfony\\Component\\Serializer\\Encoder\\DecoderInterface\"",
        ),
    );
}

/// `new DummyEntityWithStringAndDateTime($bar, new
/// \DateTimeImmutable($date))`.
fn entity_with_date(bar: &str, date: &str) -> Value {
    let date = Value::new_object(DateTimeImmutable::new(date, None).unwrap());
    declared::value(
        &local("DummyEntityWithStringAndDateTime"),
        &[bar.into(), date],
    )
}

#[test]
fn testShutdownKeepsTheSerializerUsable() {
    let serializer = new_serializer(
        vec![
            Arc::new(DateTimeNormalizer::default()),
            object_normalizer(ObjectNormalizerArgs::default()),
        ],
        vec![json()],
    );
    serializer.shutdown();

    let object = entity_with_date("foo", "2026-10-21T00:00:00+00:00");
    let json = "{\"bar\":\"foo\",\"date\":\"2026-10-21T00:00:00+00:00\"}";

    assert_eq!(json, serialize(&serializer, &object, "json", &ctx()));
    assert_equals(
        object,
        &deserialize(
            &serializer,
            json,
            &local("DummyEntityWithStringAndDateTime"),
        )
        .unwrap(),
    );
}

#[test]
fn testShutdownLetsPhpFreeTheSerializerWithoutTheGarbageCollector() {
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs::default())],
        vec![Arc::new(XmlEncoder::default())],
    );
    serialize(
        &serializer,
        &declared::value(&fixture("DummyNullableInt"), &[]),
        "xml",
        &ctx(),
    );
    serializer.shutdown();

    let weak = Arc::downgrade(&serializer);
    drop(serializer);

    assert!(weak.upgrade().is_none());
}

#[test]
fn testTheNormalizersOfAFreedSerializerThrow() {
    let normalizer = object_normalizer(ObjectNormalizerArgs::default());
    new_serializer(vec![normalizer.clone()], vec![]).shutdown();

    expect_error(
        crate::normalizer::support::normalize(
            &normalizer,
            &entity_with_date("foo", "now"),
            None,
            &ctx(),
        ),
        "LogicException",
        Some("The serializer was released when the kernel shut down."),
    );
}

#[test]
fn testNormalizeNoMatch() {
    let serializer = new_serializer(vec![Arc::new(Stub::normalizer())], Vec::new());
    expect_error(
        serializer.normalize(&StdClass::object(PhpArray::new()), Some("xml"), &ctx()),
        "UnexpectedValueException",
        None,
    );
}

#[test]
fn testNormalizeTraversable() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    let result = serialize(
        &serializer,
        &Value::Object(fixtures::new_traversable_dummy()),
        "json",
        &ctx(),
    );
    assert_eq!("{\"foo\":\"foo\",\"bar\":\"bar\"}", result);
}

/// `$serializer = new Serializer(); $serializer->normalize($pairs)`.
fn normalize_generator(pairs: Vec<(Value, Value)>) -> Value {
    new_serializer(Vec::new(), Vec::new())
        .normalize(&generator(pairs), None, &ctx())
        .unwrap()
}

#[test]
fn testNormalizeGeneratorWithRepeatedKeys() {
    let pairs = [(0, "a"), (1, "b"), (0, "c"), (1, "d"), (2, "e")]
        .map(|(key, value)| (Value::Int(key), Value::from(value)));

    let normalized = normalize_generator(pairs.into());

    assert!(normalized.identical(&php_array!["a", "b", "c", "d", "e"].into()));
}

#[test]
fn testNormalizeTraversableKeepsItsKeys() {
    let pairs = [
        (Value::Int(3), "a"),
        (Value::from("foo"), "b"),
        (Value::Int(0), "c"),
        (Value::from("foo"), "d"),
    ]
    .map(|(key, value)| (key, Value::from(value)));

    let normalized = normalize_generator(pairs.into());

    assert!(normalized.identical(&php_array![3 => "a", "foo" => "d", 0 => "c"].into()));
}

#[test]
fn testNormalizeGivesPriorityToInterfaceOverTraversable() {
    let serializer = new_serializer(vec![Arc::new(CustomNormalizer::new())], vec![json()]);
    let result = serialize(
        &serializer,
        &Value::Object(fixtures::new_normalizable_traversable_dummy()),
        "json",
        &ctx(),
    );
    assert_eq!(
        "{\"foo\":\"normalizedFoo\",\"bar\":\"normalizedBar\"}",
        result
    );
}

#[test]
fn testNormalizeOnDenormalizer() {
    let serializer = new_serializer(vec![Arc::new(TestDenormalizer)], Vec::new());
    expect_error(
        serializer.normalize(&StdClass::object(PhpArray::new()), Some("json"), &ctx()),
        "UnexpectedValueException",
        None,
    );
}

#[test]
fn testDenormalizeNoMatch() {
    let serializer = new_serializer(vec![Arc::new(Stub::normalizer())], Vec::new());
    expect_error(
        serializer.denormalize(Value::from("foo"), "stdClass", None, &ctx()),
        "UnexpectedValueException",
        None,
    );
}

#[test]
fn testDenormalizeOnObjectThatOnlySupportsDenormalization() {
    fixtures::declare_denormalizable_dummy();
    let serializer = new_serializer(vec![Arc::new(CustomNormalizer::new())], Vec::new());
    let obj = serializer
        .denormalize(
            Value::from("foo"),
            fixtures::DENORMALIZABLE_DUMMY,
            Some("xml"),
            &ctx(),
        )
        .unwrap();
    assert!(
        obj.as_object()
            .unwrap()
            .instance_of(fixtures::DENORMALIZABLE_DUMMY)
    );
}

#[test]
fn testDenormalizeOnNormalizer() {
    let serializer = new_serializer(vec![Arc::new(TestNormalizer)], Vec::new());
    let data = php_array!["title" => "foo", "numbers" => php_array![5, 3]];
    expect_error(
        serializer.denormalize(json_encode(&data.into()), "stdClass", Some("json"), &ctx()),
        "UnexpectedValueException",
        None,
    );
}

#[test]
fn testCustomNormalizerCanNormalizeCollectionsAndScalar() {
    let serializer = new_serializer(vec![Arc::new(TestNormalizer)], Vec::new());
    let normalize = |data: Value| serializer.normalize(&data, None, &ctx()).unwrap();
    assert!(normalize(php_array!["a", "b"].into()).is_null());
    assert!(normalize(Value::new_object(ArrayObject::new(php_array!["c", "d"]))).is_null());
    assert!(normalize(PhpArray::new().into()).is_null());
    assert!(normalize(Value::from("test")).is_null());
}

#[test]
fn testNormalizeWithSupportOnData() {
    let normalizer1 = Stub {
        supported_types: vec![("*".to_owned(), Some(false))],
        supports_normalization: Some(Box::new(|data: &Value| {
            data.as_object().is_some_and(|o| {
                o.properties()
                    .get(&"test".into())
                    .is_some_and(|v| !v.is_null())
            })
        })),
        normalized: Value::from("test1"),
        ..Stub::normalizer()
    };
    let normalizer2 = Stub {
        supported_types: vec![("*".to_owned(), Some(false))],
        supports_normalization: Some(Box::new(|_: &Value| true)),
        normalized: Value::from("test2"),
        ..Stub::normalizer()
    };
    let serializer = new_serializer(
        vec![Arc::new(normalizer1), Arc::new(normalizer2)],
        Vec::new(),
    );

    let data = StdClass::object(php_array!["test" => true]);
    assert_equals(
        Value::from("test1"),
        &serializer.normalize(&data, None, &ctx()).unwrap(),
    );
    assert_equals(
        Value::from("test2"),
        &serializer
            .normalize(&StdClass::object(PhpArray::new()), None, &ctx())
            .unwrap(),
    );
}

#[test]
fn testDenormalizeWithSupportOnData() {
    let denormalizer1 = Stub {
        supported_types: vec![("*".to_owned(), Some(false))],
        supports_denormalization: Some(Box::new(|data: &Value, _: &str| {
            data.as_array()
                .is_some_and(|a| a.get(&"test1".into()).is_some_and(|v| !v.is_null()))
        })),
        denormalized: Value::from("test1"),
        ..Stub::denormalizer()
    };
    let denormalizer2 = Stub {
        supported_types: vec![("*".to_owned(), Some(false))],
        supports_denormalization: Some(Box::new(|_: &Value, _: &str| true)),
        denormalized: Value::from("test2"),
        ..Stub::denormalizer()
    };
    let serializer = new_serializer(
        vec![Arc::new(denormalizer1), Arc::new(denormalizer2)],
        Vec::new(),
    );

    assert_equals(
        Value::from("test1"),
        &serializer
            .denormalize(php_array!["test1" => true].into(), "test", None, &ctx())
            .unwrap(),
    );
    assert_equals(
        Value::from("test2"),
        &serializer
            .denormalize(PhpArray::new().into(), "test", None, &ctx())
            .unwrap(),
    );
}

#[test]
fn testSerialize() {
    let serializer = new_serializer(vec![get_set_normalizer()], vec![json()]);
    let data = model_data();
    let result = serialize(&serializer, &model_from_array(&data), "json", &ctx());
    assert_equals(json_encode(&data.into()), &Value::from(result));
}

#[test]
fn testSerializeScalar() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    assert_eq!(
        "\"foo\"",
        serialize(&serializer, &Value::from("foo"), "json", &ctx())
    );
}

#[test]
fn testSerializeArrayOfScalars() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    let data: Value = php_array!["foo", php_array![5, 3]].into();
    let result = serialize(&serializer, &data, "json", &ctx());
    assert_equals(json_encode(&data), &Value::from(result));
}

#[test]
fn testSerializeEmpty() {
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs::default())],
        vec![json()],
    );
    let data: Value = php_array!["foo" => StdClass::object(PhpArray::new())].into();

    // Old buggy behaviour
    assert_eq!(
        "{\"foo\":[]}",
        serialize(&serializer, &data, "json", &ctx())
    );

    assert_eq!(
        "{\"foo\":{}}",
        serialize(
            &serializer,
            &data,
            "json",
            &php_array!["preserve_empty_objects" => true]
        )
    );
}

#[test]
fn testSerializeNoEncoder() {
    let serializer = new_serializer(Vec::new(), Vec::new());
    expect_error(
        serializer.serialize(&model_data().into(), "json", &ctx()),
        "UnexpectedValueException",
        None,
    );
}

#[test]
fn testSerializeNoNormalizer() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    expect_error(
        serializer.serialize(&model_from_array(&model_data()), "json", &ctx()),
        "LogicException",
        None,
    );
}

/// `$model->toArray()`.
fn to_array(model: &Value) -> Value {
    let model = model.as_object().unwrap();
    php_array![
        "title" => declared::call(model, "getTitle", &[]),
        "numbers" => declared::call(model, "getNumbers", &[]),
    ]
    .into()
}

#[test]
fn testDeserialize() {
    let serializer = new_serializer(vec![get_set_normalizer()], vec![json()]);
    let data = model_data();
    let result = serializer
        .deserialize(
            &json_encode(&data.clone().into()),
            &local("Model"),
            "json",
            &ctx(),
        )
        .unwrap();
    assert_equals(data, &to_array(&result));
}

#[test]
fn testDeserializeUseCache() {
    let serializer = new_serializer(vec![get_set_normalizer()], vec![json()]);
    serializer
        .deserialize(
            &json_encode(&model_data().into()),
            &local("Model"),
            "json",
            &ctx(),
        )
        .unwrap();
    let data = php_array!["title" => "bar", "numbers" => php_array![2, 8]];
    let result = serializer
        .deserialize(
            &json_encode(&data.clone().into()),
            &local("Model"),
            "json",
            &ctx(),
        )
        .unwrap();
    assert_equals(data, &to_array(&result));
}

#[test]
fn testDeserializeNoNormalizer() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    expect_error(
        serializer.deserialize(
            &json_encode(&model_data().into()),
            &local("Model"),
            "json",
            &ctx(),
        ),
        "LogicException",
        None,
    );
}

#[test]
fn testDeserializeWrongNormalizer() {
    let serializer = new_serializer(vec![Arc::new(CustomNormalizer::new())], vec![json()]);
    expect_error(
        serializer.deserialize(
            &json_encode(&model_data().into()),
            &local("Model"),
            "json",
            &ctx(),
        ),
        "UnexpectedValueException",
        None,
    );
}

#[test]
fn testDeserializeNoEncoder() {
    let serializer = new_serializer(Vec::new(), Vec::new());
    expect_error(
        serializer.deserialize(
            &json_encode(&model_data().into()),
            &local("Model"),
            "json",
            &ctx(),
        ),
        "UnexpectedValueException",
        None,
    );
}

#[test]
fn testDeserializeSupported() {
    let serializer = new_serializer(vec![get_set_normalizer()], Vec::new());
    assert!(
        serializer
            .supports_denormalization(
                &json_encode(&model_data().into()),
                &local("Model"),
                Some("json"),
                &ctx()
            )
            .unwrap()
    );
}

#[test]
fn testDeserializeNotSupported() {
    let serializer = new_serializer(vec![get_set_normalizer()], Vec::new());
    assert!(
        !serializer
            .supports_denormalization(
                &json_encode(&model_data().into()),
                "stdClass",
                Some("json"),
                &ctx()
            )
            .unwrap()
    );
}

#[test]
fn testDeserializeNotSupportedMissing() {
    let serializer = new_serializer(Vec::new(), Vec::new());
    assert!(
        !serializer
            .supports_denormalization(
                &json_encode(&model_data().into()),
                &local("Model"),
                Some("json"),
                &ctx()
            )
            .unwrap()
    );
}

#[test]
fn testEncode() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    let data: Value = php_array!["foo", php_array![5, 3]].into();
    let result = serializer.encode(&data, "json", &ctx()).unwrap();
    assert_equals(json_encode(&data), &Value::from(result));
}

#[test]
fn testDecode() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    let data: Value = php_array!["foo", php_array![5, 3]].into();
    let encoded = json_encode(&data);
    let result = serializer
        .decode(
            php2rs_compatibility_tools::value::ops::to_string(&encoded)
                .unwrap()
                .as_bytes(),
            "json",
            &ctx(),
        )
        .unwrap();
    assert_equals(data, &result);
}

#[test]
fn testSupportsArrayDeserialization() {
    let serializer = new_serializer(
        vec![
            get_set_normalizer(),
            property_normalizer(),
            object_normalizer(ObjectNormalizerArgs::default()),
            Arc::new(CustomNormalizer::new()),
            Arc::new(ArrayDenormalizer::default()),
        ],
        vec![json()],
    );
    assert!(
        serializer
            .supports_denormalization(
                &PhpArray::new().into(),
                &format!("{}[]", local("Model")),
                Some("json"),
                &ctx()
            )
            .unwrap()
    );
}

#[test]
fn testDeserializeArray() {
    let json_data = "[{\"title\":\"foo\",\"numbers\":[5,3]},{\"title\":\"bar\",\"numbers\":[2,8]}]";
    let serializer = new_serializer(
        vec![get_set_normalizer(), Arc::new(ArrayDenormalizer::default())],
        vec![json()],
    );
    let expected_data = php_array![
        model_from_array(&model_data()),
        model_from_array(&php_array!["title" => "bar", "numbers" => php_array![2, 8]]),
    ];
    assert_equals(
        expected_data,
        &serializer
            .deserialize(
                &Value::from(json_data),
                &format!("{}[]", local("Model")),
                "json",
                &ctx(),
            )
            .unwrap(),
    );
}

#[test]
fn testNormalizerAware() {
    let normalizer_aware = Arc::new(Stub {
        class: "MockObject_NormalizerAwareNormalizer",
        ..Stub::normalizer()
    });
    new_serializer(vec![normalizer_aware.clone()], Vec::new());
    assert_eq!(1, Stub::calls(&normalizer_aware.set_normalizer_calls));
}

#[test]
fn testDenormalizerAware() {
    let denormalizer_aware = Arc::new(Stub {
        class: "MockObject_DenormalizerAwareDenormalizer",
        ..Stub::denormalizer()
    });
    new_serializer(vec![denormalizer_aware.clone()], Vec::new());
    assert_eq!(1, Stub::calls(&denormalizer_aware.set_denormalizer_calls));
}

#[test]
fn testDeserializeObjectConstructorWithObjectTypeHint() {
    let json_data = "{\"bar\":{\"value\":\"baz\"}}";
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs::default())],
        vec![json()],
    );
    let expected = declared::value(
        &local("Foo"),
        &[declared::value(&local("Bar"), &[Value::from("baz")])],
    );
    assert_equals(
        expected,
        &serializer
            .deserialize(&Value::from(json_data), &local("Foo"), "json", &ctx())
            .unwrap(),
    );
}

#[test]
fn testSerializerUsesSupportedTypesMethod() {
    let never_called_normalizer = Arc::new(Stub {
        class: "MockObject_DummyNormalizer",
        denormalizer: true,
        supported_types: vec![(local("Foo"), Some(true)), (local("Bar"), Some(false))],
        ..Stub::normalizer()
    });
    let supported_and_cached_normalizer = Arc::new(Stub {
        class: "MockObject_DummyNormalizer",
        denormalizer: true,
        supported_types: vec![(local("Model"), Some(true))],
        supports_normalization: Some(Box::new(|_: &Value| true)),
        normalized: php_array!["foo" => "bar"].into(),
        supports_denormalization: Some(Box::new(|_: &Value, _: &str| true)),
        denormalized: declared::value(&local("Model"), &[]),
        ..Stub::normalizer()
    });

    let serializer = new_serializer(
        vec![
            never_called_normalizer.clone(),
            supported_and_cached_normalizer.clone(),
            object_normalizer(ObjectNormalizerArgs::default()),
        ],
        vec![json()],
    );

    // Normalization process
    let model = || declared::value(&local("Model"), &[]);
    serializer
        .normalize(&model(), Some("json"), &ctx())
        .unwrap();
    serializer
        .normalize(&model(), Some("json"), &ctx())
        .unwrap();

    // Denormalization pass
    serializer
        .denormalize(Value::from("foo"), &local("Model"), Some("json"), &ctx())
        .unwrap();
    serializer
        .denormalize(Value::from("foo"), &local("Model"), Some("json"), &ctx())
        .unwrap();

    // once for normalization, once for denormalization
    assert_eq!(
        2,
        Stub::calls(&never_called_normalizer.get_supported_types_calls)
    );
    assert_eq!(
        0,
        Stub::calls(&never_called_normalizer.supports_normalization_calls)
    );
    assert_eq!(0, Stub::calls(&never_called_normalizer.normalize_calls));
    assert_eq!(
        0,
        Stub::calls(&never_called_normalizer.supports_denormalization_calls)
    );
    assert_eq!(0, Stub::calls(&never_called_normalizer.denormalize_calls));

    assert_eq!(
        2,
        Stub::calls(&supported_and_cached_normalizer.get_supported_types_calls)
    );
    assert_eq!(
        1,
        Stub::calls(&supported_and_cached_normalizer.supports_normalization_calls)
    );
    assert_eq!(
        2,
        Stub::calls(&supported_and_cached_normalizer.normalize_calls)
    );
    assert_eq!(
        1,
        Stub::calls(&supported_and_cached_normalizer.supports_denormalization_calls)
    );
    assert_eq!(
        2,
        Stub::calls(&supported_and_cached_normalizer.denormalize_calls)
    );
}

#[test]
#[expect(clippy::approx_constant, reason = "the upstream test's values")]
fn testNormalizeScalar() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    let s = |value: Value| serialize(&serializer, &value, "json", &ctx());
    assert_eq!("42", s(Value::Int(42)));
    assert_eq!("true", s(Value::Bool(true)));
    assert_eq!("false", s(Value::Bool(false)));
    assert_eq!("3.14", s(Value::Float(3.14)));
    assert_eq!("3.14", s(Value::Float(31.4e-1)));
    assert_eq!("\"  spaces  \"", s(Value::from("  spaces  ")));
    assert_eq!("\"@Ca$e%\"", s(Value::from("@Ca$e%")));
}

#[test]
#[expect(clippy::approx_constant, reason = "the upstream test's values")]
fn testNormalizeScalarArray() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    let s = |value: PhpArray| serialize(&serializer, &value.into(), "json", &ctx());
    assert_eq!("[42]", s(php_array![42]));
    assert_eq!("[true,false]", s(php_array![true, false]));
    assert_eq!("[3.14,3.24]", s(php_array![3.14, 32.4e-1]));
    assert_eq!(
        "[\"  spaces  \",\"@Ca$e%\"]",
        s(php_array!["  spaces  ", "@Ca$e%"])
    );
}

fn deserialize(serializer: &Serializer, data: &str, ty: &str) -> Result<Value> {
    serializer.deserialize(&Value::from(data), ty, "json", &ctx())
}

#[test]
#[expect(clippy::approx_constant, reason = "the upstream test's values")]
fn testDeserializeScalar() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    let d = |data: &str, ty: &str| deserialize(&serializer, data, ty).unwrap();
    assert_eq!(Value::Int(42), d("42", "int"));
    assert_eq!(Value::Bool(true), d("true", "bool"));
    assert_eq!(Value::Float(3.14), d("3.14", "float"));
    assert_eq!(Value::Float(3.14), d("31.4e-1", "float"));
    assert_eq!(Value::from("  spaces  "), d("\"  spaces  \"", "string"));
    assert_eq!(Value::from("@Ca$e%"), d("\"@Ca$e%\"", "string"));
}

#[test]
fn testDeserializeLegacyScalarType() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    expect_error(
        deserialize(&serializer, "42", "integer"),
        "LogicException",
        None,
    );
}

#[test]
fn testDeserializeScalarTypeToCustomType() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    expect_error(
        deserialize(&serializer, "\"something\"", &local("Foo")),
        "LogicException",
        None,
    );
}

#[test]
fn testDeserializeNonscalarTypeToScalar() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    expect_error(
        deserialize(&serializer, "{\"foo\":true}", "string"),
        "NotNormalizableValueException",
        None,
    );
}

#[test]
fn testDeserializeInconsistentScalarType() {
    let serializer = new_serializer(Vec::new(), vec![json()]);
    expect_error(
        deserialize(&serializer, "\"42\"", "int"),
        "NotNormalizableValueException",
        None,
    );
}

#[test]
#[expect(clippy::approx_constant, reason = "the upstream test's values")]
fn testDeserializeScalarArray() {
    let serializer = new_serializer(vec![Arc::new(ArrayDenormalizer::default())], vec![json()]);
    let d = |data: &str, ty: &str| deserialize(&serializer, data, ty).unwrap();
    assert_eq!(Value::from(php_array![42]), d("[42]", "int[]"));
    assert_eq!(
        Value::from(php_array![true, false]),
        d("[true,false]", "bool[]")
    );
    assert_eq!(
        Value::from(php_array![3.14, 3.24]),
        d("[3.14,32.4e-1]", "float[]")
    );
    assert_eq!(
        Value::from(php_array!["  spaces  ", "@Ca$e%"]),
        d("[\"  spaces  \",\"@Ca$e%\"]", "string[]")
    );
}

#[test]
fn testDeserializeInconsistentScalarArray() {
    let serializer = new_serializer(vec![Arc::new(ArrayDenormalizer::default())], vec![json()]);
    expect_error(
        deserialize(&serializer, "[\"42\"]", "int[]"),
        "NotNormalizableValueException",
        None,
    );
}

#[test]
fn testEmptyArrayAsObjectDefaultContext() {
    let serializer = Serializer::new(
        Vec::new(),
        Vec::new(),
        php_array![EMPTY_ARRAY_AS_OBJECT => true],
    )
    .unwrap();
    assert_equals(
        Value::new_object(ArrayObject::new(PhpArray::new())),
        &serializer
            .normalize(&PhpArray::new().into(), None, &ctx())
            .unwrap(),
    );
}

#[test]
fn testPreserveEmptyObjectsAsDefaultContext() {
    let serializer = Serializer::new(
        Vec::new(),
        Vec::new(),
        php_array!["preserve_empty_objects" => true],
    )
    .unwrap();
    assert_equals(
        Value::new_object(ArrayObject::new(PhpArray::new())),
        &serializer
            .normalize(
                &Value::new_object(ArrayIterator::new(PhpArray::new())),
                None,
                &ctx(),
            )
            .unwrap(),
    );
}

#[test]
fn testNotNormalizableValueExceptionMessageForAResource() {
    let serializer = new_serializer(Vec::new(), Vec::new());
    let resource = php2rs_compatibility_tools::value::stream::tmpfile().unwrap();
    expect_error(
        serializer.normalize(&Value::Resource(resource), None, &ctx()),
        "NotNormalizableValueException",
        Some("An unexpected value could not be normalized: \"stream\" resource"),
    );
}

fn fixture(name: &str) -> String {
    declared::fixture(name)
}

/// `$loaderMock` of
/// testDeserializeAndSerializeAbstractObjectsWithTheClassMetadataDiscriminatorResolver.
#[derive(Debug)]
struct AbstractDummyLoaderMock;

impl ClassMetadataFactoryInterface for AbstractDummyLoaderMock {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        if let ClassOrObject::Class(class) = value
            && *class == fixture("Attributes\\AbstractDummy")
        {
            return Ok(Arc::new(ClassMetadata::new(
                &fixture("Attributes\\AbstractDummy"),
                Some(ClassDiscriminatorMapping::new(
                    "type",
                    vec![
                        (
                            "first".to_owned(),
                            fixture("Attributes\\AbstractDummyFirstChild"),
                        ),
                        (
                            "second".to_owned(),
                            fixture("Attributes\\AbstractDummySecondChild"),
                        ),
                    ],
                    None,
                )),
            )));
        }
        Err(Error::invalid_argument(""))
    }

    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool {
        matches!(value, ClassOrObject::Class(class) if *class == fixture("Attributes\\AbstractDummy"))
    }
}

#[test]
fn testDeserializeAndSerializeAbstractObjectsWithTheClassMetadataDiscriminatorResolver() {
    declared::declare();
    let example = declared::new(
        &fixture("Attributes\\AbstractDummyFirstChild"),
        &[Value::from("foo-value"), Value::from("bar-value")],
    );
    declared::call(
        &example,
        "setQuux",
        &[declared::value(
            &fixture("DummyFirstChildQuux"),
            &[Value::from("quux")],
        )],
    );

    let discriminator_resolver = Arc::new(ClassDiscriminatorFromClassMetadata::new(Arc::new(
        AbstractDummyLoaderMock,
    )));
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
            class_discriminator_resolver: Some(discriminator_resolver),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    );

    let json_data = "{\"type\":\"first\",\"quux\":{\"value\":\"quux\"},\"bar\":\"bar-value\",\"baz\":null,\"foo\":\"foo-value\"}";

    let deserialized = deserialize(
        &serializer,
        json_data,
        &fixture("Attributes\\AbstractDummy"),
    )
    .unwrap();
    assert_equals(Value::Object(example), &deserialized);

    assert_eq!(
        json_data,
        serialize(&serializer, &deserialized, "json", &ctx())
    );
}

fn attribute_factory() -> Arc<ClassMetadataFactory> {
    Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )))
}

/// `serializerWithClassDiscriminator()`.
fn serializer_with_class_discriminator() -> Arc<Serializer> {
    let class_metadata_factory = attribute_factory();
    new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            class_metadata_factory: Some(class_metadata_factory.clone()),
            property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
            class_discriminator_resolver: Some(Arc::new(ClassDiscriminatorFromClassMetadata::new(
                class_metadata_factory,
            ))),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    )
}

#[test]
fn testDeserializeAndSerializeInterfacedObjectsWithTheClassMetadataDiscriminatorResolver() {
    declared::declare();
    let example = declared::new(&fixture("DummyMessageNumberOne"), &[]);
    write(&example, "one", Value::Int(1));

    let json_data = "{\"type\":\"one\",\"one\":1,\"two\":null}";

    let serializer = serializer_with_class_discriminator();
    let deserialized =
        deserialize(&serializer, json_data, &fixture("DummyMessageInterface")).unwrap();
    assert_equals(Value::Object(example), &deserialized);

    assert_eq!(
        json_data,
        serialize(&serializer, &deserialized, "json", &ctx())
    );
}

#[test]
fn testDeserializeAndSerializeInterfacedObjectsWithTheClassMetadataDiscriminatorResolverAndGroups()
{
    declared::declare();
    let example = declared::new(&fixture("DummyMessageNumberOne"), &[]);
    write(&example, "two", Value::Int(2));

    let serializer = serializer_with_class_discriminator();
    let groups = php_array!["groups" => php_array!["two"]];
    let deserialized = serializer
        .deserialize(
            &Value::from("{\"type\":\"one\",\"one\":1,\"two\":2}"),
            &fixture("DummyMessageInterface"),
            "json",
            &groups,
        )
        .unwrap();

    assert_equals(Value::Object(example), &deserialized);

    assert_eq!(
        "{\"two\":2,\"type\":\"one\"}",
        serialize(&serializer, &deserialized, "json", &groups)
    );
}

#[test]
fn testDeserializeAndSerializeNestedInterfacedObjectsWithTheClassMetadataDiscriminator() {
    declared::declare();
    let nested = declared::new(&fixture("DummyMessageNumberOne"), &[]);
    write(&nested, "one", Value::from("foo"));

    let example = declared::new(&fixture("DummyMessageNumberTwo"), &[]);
    declared::call(&example, "setNested", &[Value::Object(nested)]);
    let example = Value::Object(example);

    let serializer = serializer_with_class_discriminator();

    let encoded = serialize(&serializer, &example, "json", &ctx());
    let deserialized =
        deserialize(&serializer, &encoded, &fixture("DummyMessageInterface")).unwrap();

    assert_equals(example, &deserialized);
}

#[test]
fn testDeserializeAndSerializeNestedAbstractAndInterfacedObjectsWithTheClassMetadataDiscriminator()
{
    let example = declared::value(&fixture("DummyMessageNumberThree"), &[]);

    let serializer = serializer_with_class_discriminator();

    let encoded = serialize(&serializer, &example, "json", &ctx());
    let deserialized =
        deserialize(&serializer, &encoded, &fixture("DummyMessageInterface")).unwrap();

    assert_equals(example, &deserialized);
}

/// currentType, expectedTypes, path, useMessageForUser and message of a
/// `NotNormalizableValueException`.
#[test]
fn testSerializeAndDeserializeObjectsWhoseClassIsMappedToSeveralDiscriminatorTypes() {
    let serializer = serializer_with_class_discriminator();
    let documents = ["current", "previous"]
        .map(|ty| declared::value(&local("DummyPassportDocument"), &[ty.into()]));

    assert_eq!(
        "[{\"type\":\"current\"},{\"type\":\"previous\"}]",
        serialize(
            &serializer,
            &Value::Array(PhpArray::list(documents.clone())),
            "json",
            &ctx()
        )
    );

    for document in documents {
        let json = serialize(&serializer, &document, "json", &ctx());
        let deserialized =
            deserialize(&serializer, &json, &local("DummyIdentityDocument")).unwrap();
        assert_equals(document, &deserialized);
    }
}

type ErrorRow = (
    Option<String>,
    Option<Vec<String>>,
    Option<String>,
    bool,
    String,
);

/// The getters of a `NotNormalizableValueException`, as the tests list
/// them: currentType, expectedTypes, path, useMessageForUser, message.
fn not_normalizable(error: &Error) -> ErrorRow {
    let n = error
        .not_normalizable_value()
        .expect("a NotNormalizableValueException");
    (
        n.current_type.clone(),
        n.expected_types.clone(),
        n.path.clone(),
        n.use_message_for_user,
        error.get_message().to_owned(),
    )
}

type Expected<'a> = (&'a str, &'a [&'a str], &'a str, bool, &'a str);

fn expected(rows: &[Expected<'_>]) -> Vec<ErrorRow> {
    rows.iter()
        .map(|(current, types, path, user, message)| {
            (
                Some((*current).to_owned()),
                Some(types.iter().map(|t| (*t).to_owned()).collect()),
                Some((*path).to_owned()),
                *user,
                (*message).to_owned(),
            )
        })
        .collect()
}

#[test]
fn testExceptionWhenTypeIsNotKnownInDiscriminator() {
    let error = expect_error(
        deserialize(
            &serializer_with_class_discriminator(),
            "{\"type\":\"second\",\"one\":1}",
            &fixture("DummyMessageInterface"),
        ),
        "NotNormalizableValueException",
        None,
    );
    assert_eq!(
        expected(&[(
            "string",
            &["string"],
            "type",
            true,
            "The type \"second\" is not a valid value."
        )]),
        vec![not_normalizable(&error)]
    );
}

#[test]
fn testExceptionWhenTypeIsNotInTheBodyToDeserialiaze() {
    let error = expect_error(
        deserialize(
            &serializer_with_class_discriminator(),
            "{\"one\":1}",
            &fixture("DummyMessageInterface"),
        ),
        "NotNormalizableValueException",
        None,
    );
    assert_eq!(
        expected(&[(
            "null",
            &["string"],
            "type",
            false,
            "Type property \"type\" not found for the abstract object \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\DummyMessageInterface\"."
        )]),
        vec![not_normalizable(&error)]
    );
}

fn array_object(array: PhpArray) -> Value {
    Value::new_object(ArrayObject::new(array))
}

fn collection_serializer() -> Arc<Serializer> {
    new_serializer(
        vec![
            property_normalizer(),
            object_normalizer(ObjectNormalizerArgs::default()),
            Arc::new(ArrayDenormalizer::default()),
        ],
        vec![json()],
    )
}

#[test]
fn testNormalizeTransformEmptyArrayObjectToArray() {
    let serializer = collection_serializer();

    let object: Value = php_array![
        "foo" => array_object(PhpArray::new()),
        "bar" => array_object(php_array!["notempty"]),
        "baz" => array_object(php_array!["nested" => array_object(PhpArray::new())]),
        "a" => array_object(php_array!["nested" => PhpArray::new()]),
        "b" => PhpArray::new(),
    ]
    .into();

    assert_eq!(
        "{\"foo\":[],\"bar\":[\"notempty\"],\"baz\":{\"nested\":[]},\"a\":{\"nested\":[]},\"b\":[]}",
        serialize(&serializer, &object, "json", &ctx())
    );
}

const FILE: &str = "/work/upstream/symfony/serializer/Tests/SerializerTest.php";

/// `new class { public $map = ...; }` at `line`.
fn map_class(line: u32, map: PhpArray) -> Value {
    let name = declared::anonymous(FILE, line);
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let info = ClassInfo::new(&name).property(
            declared::declared_property(&name, "map", Visibility::Public, None)
                .default_value(map.into()),
        );
        declared::define(info, &[], ClassAttributes::default());
    }
    declared::value(&name, &[])
}

/// `$this->map = $map;`
fn set_map(this: &declared::This<'_>, args: &[Value]) -> std::result::Result<Value, Thrown> {
    this.set("map", args[0].clone())?;
    Ok(Value::Null)
}

/// `new class($map) { public $map; public function __construct(\ArrayObject $map) { ... } }`
/// at `line`.
fn map_constructor_class(line: u32, map: Value) -> Value {
    let name = declared::anonymous(FILE, line);
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let info = ClassInfo::new(&name)
            .property(declared::declared_property(
                &name,
                "map",
                Visibility::Public,
                None,
            ))
            .method(declared::signature(&name, "__construct(ArrayObject map)"));
        declared::define(
            info,
            &[("__construct", set_map)],
            ClassAttributes::default(),
        );
    }
    declared::value(&name, &[map])
}

/// `provideObjectOrCollectionTests()`.
fn object_or_collection_data() -> Value {
    php_array![
        "a1" => array_object(PhpArray::new()),
        "a2" => array_object(php_array!["k" => "v"]),
        "b1" => PhpArray::new(),
        "b2" => php_array!["k" => "v"],
        "c1" => array_object(php_array!["nested" => array_object(PhpArray::new())]),
        "c2" => array_object(php_array!["nested" => array_object(php_array!["k" => "v"])]),
        "d1" => array_object(php_array!["nested" => PhpArray::new()]),
        "d2" => array_object(php_array!["nested" => php_array!["k" => "v"]]),
        "e1" => map_class(618, PhpArray::new()),
        "e2" => map_class(621, php_array!["k" => "v"]),
        "f1" => map_constructor_class(624, array_object(PhpArray::new())),
        "f2" => map_constructor_class(632, array_object(php_array!["k" => "v"])),
        "g1" => declared::value(&local("Baz"), &[PhpArray::new().into()]),
        "g2" => declared::value(&local("Baz"), &[php_array!["greg"].into()]),
    ]
    .into()
}

#[test]
fn testNormalizeWithCollection() {
    let expected = "{\"a1\":[],\"a2\":{\"k\":\"v\"},\"b1\":[],\"b2\":{\"k\":\"v\"},\"c1\":{\"nested\":[]},\"c2\":{\"nested\":{\"k\":\"v\"}},\"d1\":{\"nested\":[]},\"d2\":{\"nested\":{\"k\":\"v\"}},\"e1\":{\"map\":[]},\"e2\":{\"map\":{\"k\":\"v\"}},\"f1\":{\"map\":[]},\"f2\":{\"map\":{\"k\":\"v\"}},\"g1\":{\"list\":[],\"settings\":[]},\"g2\":{\"list\":[\"greg\"],\"settings\":[]}}";
    assert_eq!(
        expected,
        serialize(
            &collection_serializer(),
            &object_or_collection_data(),
            "json",
            &ctx()
        )
    );
}

#[test]
fn testNormalizePreserveEmptyArrayObject() {
    let expected = "{\"a1\":{},\"a2\":{\"k\":\"v\"},\"b1\":[],\"b2\":{\"k\":\"v\"},\"c1\":{\"nested\":{}},\"c2\":{\"nested\":{\"k\":\"v\"}},\"d1\":{\"nested\":[]},\"d2\":{\"nested\":{\"k\":\"v\"}},\"e1\":{\"map\":[]},\"e2\":{\"map\":{\"k\":\"v\"}},\"f1\":{\"map\":{}},\"f2\":{\"map\":{\"k\":\"v\"}},\"g1\":{\"list\":{},\"settings\":[]},\"g2\":{\"list\":[\"greg\"],\"settings\":[]}}";
    assert_eq!(
        expected,
        serialize(
            &collection_serializer(),
            &object_or_collection_data(),
            "json",
            &php_array![PRESERVE_EMPTY_OBJECTS => true]
        )
    );
}

#[test]
fn testNormalizeEmptyArrayAsObject() {
    let expected = "{\"a1\":[],\"a2\":{\"k\":\"v\"},\"b1\":{},\"b2\":{\"k\":\"v\"},\"c1\":{\"nested\":[]},\"c2\":{\"nested\":{\"k\":\"v\"}},\"d1\":{\"nested\":{}},\"d2\":{\"nested\":{\"k\":\"v\"}},\"e1\":{\"map\":{}},\"e2\":{\"map\":{\"k\":\"v\"}},\"f1\":{\"map\":[]},\"f2\":{\"map\":{\"k\":\"v\"}},\"g1\":{\"list\":[],\"settings\":{}},\"g2\":{\"list\":[\"greg\"],\"settings\":{}}}";
    assert_eq!(
        expected,
        serialize(
            &collection_serializer(),
            &object_or_collection_data(),
            "json",
            &php_array![EMPTY_ARRAY_AS_OBJECT => true]
        )
    );
}

#[test]
fn testNormalizeEmptyArrayAsObjectAndPreserveEmptyArrayObject() {
    let expected = "{\"a1\":{},\"a2\":{\"k\":\"v\"},\"b1\":{},\"b2\":{\"k\":\"v\"},\"c1\":{\"nested\":{}},\"c2\":{\"nested\":{\"k\":\"v\"}},\"d1\":{\"nested\":{}},\"d2\":{\"nested\":{\"k\":\"v\"}},\"e1\":{\"map\":{}},\"e2\":{\"map\":{\"k\":\"v\"}},\"f1\":{\"map\":{}},\"f2\":{\"map\":{\"k\":\"v\"}},\"g1\":{\"list\":{},\"settings\":{}},\"g2\":{\"list\":[\"greg\"],\"settings\":{}}}";
    assert_eq!(
        expected,
        serialize(
            &collection_serializer(),
            &object_or_collection_data(),
            "json",
            &php_array![EMPTY_ARRAY_AS_OBJECT => true, PRESERVE_EMPTY_OBJECTS => true]
        )
    );
}

/// `Tests/Fixtures/FooInterfaceDummyDenormalizer.php`.
#[derive(Debug)]
struct FooInterfaceDummyDenormalizer;

impl SupportedTypesInterface for FooInterfaceDummyDenormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![(format!("{}[]", fixture("FooDummyInterface")), Some(false))]
    }
}

impl DenormalizerInterface for FooInterfaceDummyDenormalizer {
    fn denormalize(&self, data: Value, _: &str, _: Option<&str>, _: &Context) -> Result<Value> {
        let mut result = PhpArray::new();
        for (index, item) in
            (0_i64..).zip(data.as_array().map(PhpArray::values).into_iter().flatten())
        {
            let foo_dummy = declared::new(&fixture("FooImplementationDummy"), &[]);
            let name = item
                .as_array()
                .and_then(|a| a.get(&"name".into()).cloned())
                .unwrap_or(Value::Null);
            write(&foo_dummy, "name", name);
            result.insert(Key::Int(index), Value::Object(foo_dummy));
        }
        Ok(result.into())
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        let Some(class_name) = ty.strip_suffix("[]") else {
            return Ok(false);
        };
        Ok(php2rs_rustfony_serializer::php::class_exists(class_name)
            && php2rs_rustfony_serializer::php::is_a(class_name, &fixture("FooDummyInterface")))
    }
}

impl SerializerComponent for FooInterfaceDummyDenormalizer {
    fn debug_type(&self) -> String {
        fixture("FooInterfaceDummyDenormalizer")
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

#[test]
fn testDeserializeOnObjectWithObjectCollectionProperty() {
    let serializer = new_serializer(
        vec![
            Arc::new(FooInterfaceDummyDenormalizer),
            object_normalizer(ObjectNormalizerArgs {
                property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
                ..ObjectNormalizerArgs::default()
            }),
        ],
        vec![json()],
    );

    let obj = deserialize(
        &serializer,
        "{\"foo\":[{\"name\":\"bar\"}]}",
        &fixture("ObjectCollectionPropertyDummy"),
    )
    .unwrap();
    let obj = obj.as_object().unwrap();
    assert!(obj.instance_of(&fixture("ObjectCollectionPropertyDummy")));

    let foo_dummy_objects = declared::call(obj, "getFoo", &[]);
    let foo_dummy_objects = foo_dummy_objects.as_array().unwrap();
    assert_eq!(1, foo_dummy_objects.len());

    let foo_dummy_object = foo_dummy_objects
        .get(&Key::Int(0))
        .unwrap()
        .as_object()
        .unwrap();
    assert!(foo_dummy_object.instance_of(&fixture("FooImplementationDummy")));
    assert_eq!(Value::from("bar"), declared::get(foo_dummy_object, "name"));
}

#[test]
fn testDeserializeWrappedScalar() {
    let serializer = new_serializer(
        vec![Arc::new(UnwrappingDenormalizer::default())],
        vec![json()],
    );
    assert_eq!(
        Value::Int(42),
        serializer
            .deserialize(
                &Value::from("{\"wrapper\": 42}"),
                "int",
                "json",
                &php_array![UNWRAP_PATH => "[wrapper]"]
            )
            .unwrap()
    );
}

fn reflection_extractor() -> Arc<PropertyInfoExtractor> {
    Arc::new(PropertyInfoExtractor::new(
        Vec::new(),
        vec![Arc::new(ReflectionExtractor::default())],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ))
}

fn phpdoc_reflection_extractor() -> Arc<PropertyInfoExtractor> {
    Arc::new(PropertyInfoExtractor::new(
        Vec::new(),
        vec![
            Arc::new(PhpDocExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ))
}

#[test]
fn testDeserializeNullableIntInXml() {
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            property_type_extractor: Some(reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![Arc::new(XmlEncoder::default())],
    );

    let obj = serializer
        .deserialize(
            &Value::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><DummyNullableInt><value/></DummyNullableInt>"),
            &fixture("DummyNullableInt"),
            "xml",
            &ctx(),
        )
        .unwrap();
    let obj = obj.as_object().unwrap();
    assert!(obj.instance_of(&fixture("DummyNullableInt")));
    assert!(declared::get(obj, "value").is_null());
}

#[test]
fn testDeserializeIntAsStringPropertyInXML() {
    let class_metadata_factory = attribute_factory();
    let name_converter = Arc::new(MetadataAwareNameConverter::new(
        class_metadata_factory.clone(),
        None,
    ));
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            class_metadata_factory: Some(class_metadata_factory),
            name_converter: Some(name_converter),
            property_type_extractor: Some(reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![Arc::new(XmlEncoder::default())],
    );

    let obj = serializer
        .deserialize(
            &Value::from(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?><NameAttributeDummy foo=\"123\" />",
            ),
            &fixture("Attributes\\SerializedNameAttributeDummy"),
            "xml",
            &ctx(),
        )
        .unwrap();

    assert_eq!(
        Value::from("123"),
        declared::get(obj.as_object().unwrap(), "foo")
    );
}

#[test]
fn testFalseBuiltInTypes() {
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            property_type_extractor: Some(reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    );
    let actual = deserialize(
        &serializer,
        "{\"false\":false}",
        &fixture("FalseBuiltInDummy"),
    )
    .unwrap();
    assert_equals(declared::value(&fixture("FalseBuiltInDummy"), &[]), &actual);
}

#[test]
fn testTrueBuiltInTypes() {
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            property_type_extractor: Some(reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    );
    let actual = deserialize(&serializer, "{\"true\":true}", &fixture("TrueBuiltInDummy")).unwrap();
    assert_equals(declared::value(&fixture("TrueBuiltInDummy"), &[]), &actual);
}

#[test]
fn testDeserializeUntypedFormat() {
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            property_type_extractor: Some(phpdoc_reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![Arc::new(CsvEncoder::default())],
    );
    let actual = serializer
        .deserialize(
            &Value::from("value\n,"),
            &fixture("DummyWithObjectOrNull"),
            "csv",
            &php_array![AS_COLLECTION_KEY => false],
        )
        .unwrap();
    assert_equals(
        declared::value(&fixture("DummyWithObjectOrNull"), &[Value::Null]),
        &actual,
    );
}

#[test]
fn testDeserializeAndUnwrap() {
    let json_data =
        "{\"baz\": {\"foo\": \"bar\", \"inner\": {\"title\": \"value\", \"numbers\": [5,3]}}}";

    let expected_data =
        model_from_array(&php_array!["title" => "value", "numbers" => php_array![5, 3]]);

    let serializer = new_serializer(
        vec![
            Arc::new(UnwrappingDenormalizer::new(Some(Arc::new(
                PropertyAccessor::default(),
            )))),
            object_normalizer(ObjectNormalizerArgs::default()),
        ],
        vec![json()],
    );

    assert_equals(
        expected_data,
        &serializer
            .deserialize(
                &Value::from(json_data),
                &local("Model"),
                "json",
                &php_array![UNWRAP_PATH => "[baz][inner]"],
            )
            .unwrap(),
    );
}

#[test]
fn testGroupsOnClassSerialization() {
    let obj = declared::new(&fixture("Attributes\\GroupClassDummy"), &[]);
    declared::call(&obj, "setFoo", &[Value::from("foo")]);
    declared::call(&obj, "setBar", &[Value::from("bar")]);
    declared::call(&obj, "setBaz", &[Value::from("baz")]);

    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs::default())],
        vec![json()],
    );

    assert_eq!(
        "{\"foo\":\"foo\",\"bar\":\"bar\",\"baz\":\"baz\"}",
        serialize(
            &serializer,
            &Value::Object(obj),
            "json",
            &php_array!["groups" => php_array!["a"]]
        )
    );
}

#[test]
fn testDeserializeObjectWithAsymmetricPropertyVisibility() {
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs::default())],
        vec![json()],
    );
    let data: Value = php_array![
        "type" => "This value must not be changed because the property has a private setter",
        "item" => "one",
    ]
    .into();
    let object = serializer
        .deserialize(
            &json_encode(&data),
            &fixture("AsymmetricVisibilityDummy"),
            "json",
            &ctx(),
        )
        .unwrap();
    let object = object.as_object().unwrap();

    assert_eq!(Value::from("one"), declared::get(object, "item"));
    // Value set in the constructor; must not be changed during deserialization
    assert_eq!(Value::from("final"), declared::get(object, "type"));
}

#[test]
fn testUnionTypeDeserializable() {
    let class_metadata_factory = attribute_factory();
    let serializer = new_serializer(
        vec![
            Arc::new(DateTimeNormalizer::default()),
            object_normalizer(ObjectNormalizerArgs {
                class_metadata_factory: Some(class_metadata_factory.clone()),
                property_type_extractor: Some(phpdoc_reflection_extractor()),
                class_discriminator_resolver: Some(Arc::new(
                    ClassDiscriminatorFromClassMetadata::new(class_metadata_factory),
                )),
                ..ObjectNormalizerArgs::default()
            }),
        ],
        vec![json()],
    );
    let context = php_array![FORMAT_KEY => "Y-m-d\\TH:i:sP"];
    let union = || declared::new(&local("DummyUnionType"), &[]);
    let with_changed = |changed: Value| {
        let object = union();
        declared::call(&object, "setChanged", &[changed]);
        Value::Object(object)
    };

    let actual = serializer
        .deserialize(
            &Value::from("{ \"changed\": null }"),
            &local("DummyUnionType"),
            "json",
            &context,
        )
        .unwrap();
    assert_equals(with_changed(Value::Null), &actual);

    let actual = serializer
        .deserialize(
            &Value::from("{ \"changed\": \"2022-03-22T16:15:05+0000\" }"),
            &local("DummyUnionType"),
            "json",
            &context,
        )
        .unwrap();
    let expected_date_time =
        DateTimeImmutable::create_from_format("Y-m-d\\TH:i:sP", "2022-03-22T16:15:05+0000", None)
            .unwrap();
    assert_equals(with_changed(Value::new_object(expected_date_time)), &actual);

    let actual = serializer
        .deserialize(
            &Value::from("{ \"changed\": false }"),
            &local("DummyUnionType"),
            "json",
            &context,
        )
        .unwrap();
    assert_equals(Value::Object(union()), &actual);
}

#[test]
fn testUnionTypeDeserializableWithoutAllowedExtraAttributes() {
    let class_metadata_factory = attribute_factory();
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            class_metadata_factory: Some(class_metadata_factory.clone()),
            property_type_extractor: Some(phpdoc_reflection_extractor()),
            class_discriminator_resolver: Some(Arc::new(ClassDiscriminatorFromClassMetadata::new(
                class_metadata_factory,
            ))),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    );
    let context = php_array![ALLOW_EXTRA_ATTRIBUTES => false];
    let class = local("DummyUnionWithAAndCAndB");
    let d =
        |json_data: &str| serializer.deserialize(&Value::from(json_data), &class, "json", &context);

    assert_equals(
        declared::value(
            &class,
            &[declared::value(&local("DummyATypeForUnion"), &[])],
        ),
        &d("{ \"v\": { \"a\": 0 }}").unwrap(),
    );
    assert_equals(
        declared::value(
            &class,
            &[declared::value(&local("DummyBTypeForUnion"), &[])],
        ),
        &d("{ \"v\": { \"b\": 1 }}").unwrap(),
    );
    assert_equals(
        declared::value(
            &class,
            &[declared::value(
                &local("DummyCTypeForUnion"),
                &[Value::Int(3)],
            )],
        ),
        &d("{ \"v\": { \"c\": 3 }}").unwrap(),
    );

    expect_error(
        d("{ \"v\": { \"b\": 1, \"d\": \"i am not allowed\" }}"),
        "ExtraAttributesException",
        None,
    );
}

/// The `NotNormalizableValueException`s of a `PartialDenormalizationException`.
fn partial_errors(error: &Error) -> Vec<ErrorRow> {
    error
        .partial()
        .expect("a PartialDenormalizationException")
        .not_normalizable_errors
        .iter()
        .map(not_normalizable)
        .collect()
}

/// `$th->getData()` of a `PartialDenormalizationException`.
fn partial_data(error: &Error) -> &Value {
    &error
        .partial()
        .expect("a PartialDenormalizationException")
        .data
}

/// The serializer of the tests that read `Php74Full`.
fn php74_full_serializer(
    class_metadata_factory: Option<Arc<ClassMetadataFactory>>,
) -> Arc<Serializer> {
    fixtures::declare_uid();
    new_serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            Arc::new(DateTimeNormalizer::default()),
            Arc::new(DateTimeZoneNormalizer),
            Arc::new(DataUriNormalizer::default()),
            Arc::new(UidNormalizer::default()),
            discriminator_object_normalizer(class_metadata_factory),
        ],
        vec![json()],
    )
}

/// `new ObjectNormalizer($classMetadataFactory, null, null, $extractor,
/// $classMetadataFactory ? new ClassDiscriminatorFromClassMetadata(...) : null)`.
fn discriminator_object_normalizer(
    class_metadata_factory: Option<Arc<ClassMetadataFactory>>,
) -> Component {
    let class_discriminator_resolver = class_metadata_factory.clone().map(|factory| {
        let resolver: Arc<dyn ClassDiscriminatorResolverInterface> =
            Arc::new(ClassDiscriminatorFromClassMetadata::new(factory));
        resolver
    });
    object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: class_metadata_factory.map(|f| {
            let f: Arc<dyn ClassMetadataFactoryInterface> = f;
            f
        }),
        property_type_extractor: Some(phpdoc_reflection_extractor()),
        class_discriminator_resolver,
        ..ObjectNormalizerArgs::default()
    })
}

fn collect_errors() -> Context {
    php_array![COLLECT_DENORMALIZATION_ERRORS => true]
}

/// `provideCollectDenormalizationErrors()`.
fn provided_factory(with_factory: bool) -> Option<Arc<ClassMetadataFactory>> {
    with_factory.then(attribute_factory)
}

const PHP74_FULL: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full";

#[rstest]
#[case::null(false)]
#[case::class_metadata_factory(true)]
fn testCollectDenormalizationErrors(#[case] with_factory: bool) {
    let class_metadata_factory = provided_factory(with_factory);
    let json_data = r#"
        {
            "string": null,
            "int": null,
            "float": null,
            "bool": null,
            "dateTime": null,
            "dateTimeImmutable": null,
            "dateTimeZone": null,
            "splFileInfo": null,
            "uuid": null,
            "array": null,
            "collection": [
                {
                    "string": "string"
                },
                {
                    "string": null
                }
            ],
            "php74FullWithConstructor": {},
            "php74FullWithTypedConstructor": {
                "something": "not a float",
                "somethingElse": "not a bool"
            },
            "dummyMessage": {
            },
            "nestedObject": {
                "int": "string"
            },
            "anotherCollection": null
        }"#;

    let serializer = php74_full_serializer(class_metadata_factory);

    let th = expect_error(
        serializer.deserialize(
            &Value::from(json_data),
            PHP74_FULL,
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert!(
        partial_data(&th)
            .as_object()
            .unwrap()
            .instance_of(PHP74_FULL)
    );

    let dummy_message: Expected<'_> = if with_factory {
        (
            "null",
            &["string"],
            "dummyMessage.type",
            false,
            "Type property \"type\" not found for the abstract object \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\DummyMessageInterface\".",
        )
    } else {
        (
            "array",
            &["Symfony\\Component\\Serializer\\Tests\\Fixtures\\DummyMessageInterface"],
            "dummyMessage",
            false,
            "The type of the \"dummyMessage\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\DummyMessageInterface\" (\"array\" given).",
        )
    };
    let expected_rows: Vec<Expected<'_>> = vec![
        (
            "null",
            &["string"],
            "string",
            false,
            "The type of the \"string\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"string\" (\"null\" given).",
        ),
        (
            "null",
            &["int"],
            "int",
            false,
            "The type of the \"int\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"int\" (\"null\" given).",
        ),
        (
            "null",
            &["float"],
            "float",
            false,
            "The type of the \"float\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"float\" (\"null\" given).",
        ),
        (
            "null",
            &["bool"],
            "bool",
            false,
            "The type of the \"bool\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"bool\" (\"null\" given).",
        ),
        (
            "null",
            &["string"],
            "dateTime",
            true,
            "The data is either not an string, an empty string, or null; you should pass a string that can be parsed with the passed format or a valid DateTime string.",
        ),
        (
            "null",
            &["string"],
            "dateTimeImmutable",
            true,
            "The data is either not an string, an empty string, or null; you should pass a string that can be parsed with the passed format or a valid DateTime string.",
        ),
        (
            "null",
            &["string"],
            "dateTimeZone",
            true,
            "The data is either not a string or an empty string, you should pass a string that can be parsed as a DateTimeZone.",
        ),
        (
            "null",
            &["string"],
            "splFileInfo",
            true,
            "The provided \"data:\" URI is not valid.",
        ),
        (
            "null",
            &["string"],
            "uuid",
            true,
            "The data is not a valid \"Symfony\\Component\\Uid\\Uuid\" string representation.",
        ),
        (
            "null",
            &["array"],
            "array",
            false,
            "The type of the \"array\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"array\" (\"null\" given).",
        ),
        (
            "null",
            &["string"],
            "collection[1].string",
            false,
            "The type of the \"string\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"string\" (\"null\" given).",
        ),
        (
            "null",
            &["unknown"],
            "php74FullWithConstructor.constructorArgument",
            true,
            "Failed to create object because the class misses the \"constructorArgument\" property.",
        ),
        (
            "string",
            &["float"],
            "php74FullWithTypedConstructor.something",
            false,
            "The type of the \"something\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74FullWithTypedConstructor\" must be one of \"float\" (\"string\" given).",
        ),
        (
            "string",
            &["bool"],
            "php74FullWithTypedConstructor.somethingElse",
            false,
            "The type of the \"somethingElse\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74FullWithTypedConstructor\" must be one of \"bool\" (\"string\" given).",
        ),
        dummy_message,
        (
            "string",
            &["int"],
            "nestedObject.int",
            false,
            "The type of the \"int\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\TestFoo\" must be one of \"int\" (\"string\" given).",
        ),
        (
            "null",
            &["Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full[]"],
            "anotherCollection",
            false,
            "The type of the \"anotherCollection\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full[]\" (\"null\" given).",
        ),
    ];

    assert_eq!(expected(&expected_rows), partial_errors(&th));
}

#[rstest]
#[case::null(false)]
#[case::class_metadata_factory(true)]
fn testCollectDenormalizationErrors2(#[case] with_factory: bool) {
    let json_data = r#"
        [
            {
                "string": null
            },
            {
                "string": null
            }
        ]"#;

    let serializer = new_serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            discriminator_object_normalizer(provided_factory(with_factory)),
        ],
        vec![json()],
    );

    let th = expect_error(
        serializer.deserialize(
            &Value::from(json_data),
            &format!("{PHP74_FULL}[]"),
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    let data = partial_data(&th).as_array().unwrap();
    assert_eq!(2, data.len());
    assert!(
        data.get(&Key::Int(0))
            .unwrap()
            .as_object()
            .unwrap()
            .instance_of(PHP74_FULL)
    );
    assert!(
        data.get(&Key::Int(1))
            .unwrap()
            .as_object()
            .unwrap()
            .instance_of(PHP74_FULL)
    );

    assert_eq!(
        expected(&[
            (
                "null",
                &["string"],
                "[0].string",
                false,
                "The type of the \"string\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"string\" (\"null\" given)."
            ),
            (
                "null",
                &["string"],
                "[1].string",
                false,
                "The type of the \"string\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"string\" (\"null\" given)."
            ),
        ]),
        partial_errors(&th)
    );
}

#[test]
fn testCollectDenormalizationErrorsWithoutTypeExtractor() {
    let json_data = r#"
        {
            "string": [],
            "int": [],
            "float": []
        }"#;

    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs::default())],
        vec![json()],
    );

    let th = expect_error(
        serializer.deserialize(
            &Value::from(json_data),
            PHP74_FULL,
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert!(
        partial_data(&th)
            .as_object()
            .unwrap()
            .instance_of(PHP74_FULL)
    );

    // class_exists(InvalidTypeException::class): the property accessor
    // has it.
    assert_eq!(
        expected(&[
            (
                "array",
                &["string"],
                "string",
                false,
                "Failed to denormalize attribute \"string\" value for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\": Expected argument of type \"string\", \"array\" given at property path \"string\"."
            ),
            (
                "array",
                &["int"],
                "int",
                false,
                "Failed to denormalize attribute \"int\" value for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\": Expected argument of type \"int\", \"array\" given at property path \"int\"."
            ),
            (
                "array",
                &["float"],
                "float",
                false,
                "Failed to denormalize attribute \"float\" value for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\": Expected argument of type \"float\", \"array\" given at property path \"float\"."
            ),
        ]),
        partial_errors(&th)
    );
}

const EXTRA_JSON: &str = r#"
        {
            "extra1": true,
            "collection": [
                {
                    "extra2": true
                },
                {
                    "extra3": true
                }
            ],
            "nestedObject2": {
                "extra4": true
            }
        }"#;

#[test]
fn testNoCollectExtraAttributesErrors() {
    let serializer = php74_full_serializer(Some(attribute_factory()));

    let th = expect_error(
        serializer.deserialize(
            &Value::from(EXTRA_JSON),
            PHP74_FULL,
            "json",
            &php_array![ALLOW_EXTRA_ATTRIBUTES => false, COLLECT_EXTRA_ATTRIBUTES_ERRORS => false],
        ),
        "ExtraAttributesException",
        None,
    );

    assert_eq!(
        Some(&["collection[0].extra2".to_owned()][..]),
        th.get_extra_attributes()
    );
}

#[test]
fn testCollectExtraAttributesErrors() {
    let serializer = php74_full_serializer(Some(attribute_factory()));

    let th = expect_error(
        serializer.deserialize(
            &Value::from(EXTRA_JSON),
            PHP74_FULL,
            "json",
            &php_array![ALLOW_EXTRA_ATTRIBUTES => false, COLLECT_EXTRA_ATTRIBUTES_ERRORS => true],
        ),
        "PartialDenormalizationException",
        None,
    );
    let extra_attribute_error = th
        .partial()
        .unwrap()
        .extra_attributes_error
        .as_ref()
        .unwrap();
    assert!(
        extra_attribute_error
            .is_a("Symfony\\Component\\Serializer\\Exception\\ExtraAttributesException")
    );

    assert!(
        partial_data(&th)
            .as_object()
            .unwrap()
            .instance_of(PHP74_FULL)
    );

    assert_eq!(
        Some(
            &[
                "collection[0].extra2".to_owned(),
                "collection[1].extra3".to_owned(),
                "nestedObject2.extra4".to_owned(),
                "extra1".to_owned(),
            ][..]
        ),
        extra_attribute_error.get_extra_attributes()
    );
}

#[test]
fn testCollectDenormalizationAndExtraAttributesErrors() {
    let json_data = r#"
        {
            "string": null,
            "extra1": true
        }"#;

    let serializer = php74_full_serializer(Some(attribute_factory()));

    let th = expect_error(
        serializer.deserialize(
            &Value::from(json_data),
            PHP74_FULL,
            "json",
            &php_array![
                ALLOW_EXTRA_ATTRIBUTES => false,
                COLLECT_DENORMALIZATION_ERRORS => true,
                COLLECT_EXTRA_ATTRIBUTES_ERRORS => true,
            ],
        ),
        "PartialDenormalizationException",
        None,
    );
    let extra_attribute_error = th
        .partial()
        .unwrap()
        .extra_attributes_error
        .as_ref()
        .unwrap();
    assert!(
        extra_attribute_error
            .is_a("Symfony\\Component\\Serializer\\Exception\\ExtraAttributesException")
    );

    assert!(
        partial_data(&th)
            .as_object()
            .unwrap()
            .instance_of(PHP74_FULL)
    );

    assert_eq!(
        Some(&["extra1".to_owned()][..]),
        extra_attribute_error.get_extra_attributes()
    );

    assert_eq!(
        expected(&[(
            "null",
            &["string"],
            "string",
            false,
            "The type of the \"string\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php74Full\" must be one of \"string\" (\"null\" given)."
        )]),
        partial_errors(&th)
    );
}

#[rstest]
#[case::null(false)]
#[case::class_metadata_factory(true)]
fn testCollectDenormalizationErrorsWithConstructor(#[case] with_factory: bool) {
    let serializer = new_serializer(
        vec![discriminator_object_normalizer(provided_factory(
            with_factory,
        ))],
        vec![json()],
    );
    let class = fixture("Php80WithPromotedTypedConstructor");

    let th = expect_error(
        serializer.deserialize(
            &Value::from("{\"bool\": \"bool\"}"),
            &class,
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert!(partial_data(&th).as_object().unwrap().instance_of(&class));

    assert_eq!(
        expected(&[
            (
                "string",
                &["bool"],
                "bool",
                false,
                "The type of the \"bool\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\Php80WithPromotedTypedConstructor\" must be one of \"bool\" (\"string\" given)."
            ),
            (
                "null",
                &["string"],
                "string",
                true,
                "Failed to create object because the class misses the \"string\" property."
            ),
            (
                "null",
                &["int"],
                "int",
                true,
                "Failed to create object because the class misses the \"int\" property."
            ),
        ]),
        partial_errors(&th)
    );
}

#[test]
fn testCollectDenormalizationErrorsWithInvalidConstructorTypes() {
    let json_data = "{\"string\": \"some string\", \"bool\": \"bool\", \"int\": true}";

    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            property_type_extractor: Some(reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    );
    let class = fixture("WithTypedConstructor");

    let th = expect_error(
        serializer.deserialize(&Value::from(json_data), &class, "json", &collect_errors()),
        "PartialDenormalizationException",
        None,
    );

    let object = partial_data(&th).as_object().unwrap();
    assert!(object.instance_of(&class));

    assert_eq!(Value::from("some string"), declared::get(object, "string"));
    assert_eq!(Value::Null, declared::get(object, "bool"));
    assert_eq!(Value::Null, declared::get(object, "int"));

    assert_eq!(
        expected(&[
            (
                "string",
                &["bool"],
                "bool",
                false,
                "The type of the \"bool\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\WithTypedConstructor\" must be one of \"bool\" (\"string\" given)."
            ),
            (
                "bool",
                &["int"],
                "int",
                false,
                "The type of the \"int\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\WithTypedConstructor\" must be one of \"int\" (\"bool\" given)."
            ),
        ]),
        partial_errors(&th)
    );
}

/// `new Serializer([new ObjectNormalizer(null, null, null, new
/// PropertyInfoExtractor([], [new ReflectionExtractor()]))], ['json' => new
/// JsonEncoder()])`.
fn reflection_json_serializer() -> Arc<Serializer> {
    new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            property_type_extractor: Some(reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    )
}

#[test]
fn testCollectDenormalizationErrorsDoesNotPassInvalidArgumentsToTheConstructor() {
    let serializer = reflection_json_serializer();
    let class = local("ConstructorCallsDummy");
    CONSTRUCTED.set(0);

    let e = expect_error(
        serializer.deserialize(
            &Value::from(r#"{"sortOrder": 1.5, "name": "foo"}"#),
            &class,
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(0, CONSTRUCTED.get());
    let errors: Vec<_> = partial_errors(&e)
        .into_iter()
        .map(|(current, _, path, _, _)| (path, current))
        .collect();
    assert_eq!(
        vec![(Some("sortOrder".to_owned()), Some("float".to_owned()))],
        errors
    );

    let object = partial_data(&e).as_object().unwrap();
    assert_eq!(class, object.class());
    assert_eq!(Value::from("foo"), declared::get(object, "name"));
    assert_eq!(None, object.property_store().unwrap().get("sortOrder"));
}

#[test]
fn testCollectDenormalizationErrorsChecksVariadicArguments() {
    let serializer = reflection_json_serializer();
    CONSTRUCTED.set(0);

    let e = expect_error(
        serializer.denormalize(
            php_array!["ints" => php_array![1, 1.5, 3, true]].into(),
            &local("VariadicIntDummy"),
            None,
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(0, CONSTRUCTED.get());
    let errors: Vec<_> = partial_errors(&e)
        .into_iter()
        .map(|(current, _, path, _, _)| (path, current))
        .collect();
    assert_eq!(
        vec![(Some("ints".to_owned()), Some("float".to_owned()))],
        errors
    );
    assert!(
        declared::get(partial_data(&e).as_object().unwrap(), "ints")
            .identical(&php_array![0 => 1, 2 => 3].into())
    );
}

#[test]
fn testInvalidVariadicArgumentThrowsNotNormalizableValueException() {
    let serializer = reflection_json_serializer();
    let denormalize = |ints: PhpArray| {
        serializer.denormalize(
            php_array!["ints" => ints].into(),
            &local("VariadicIntDummy"),
            None,
            &ctx(),
        )
    };

    let object = denormalize(php_array![1, 2]).unwrap();
    assert!(declared::get(object.as_object().unwrap(), "ints").identical(&php_array![1, 2].into()));

    expect_error(
        denormalize(php_array![1, "foo"]),
        "NotNormalizableValueException",
        None,
    );
}

/// `new DummyPayment(new $class($value))`.
fn payment(class: &str, value: &str) -> Value {
    let method = declared::new(&local(class), &[Value::from(value)]);
    Value::Object(declared::new(
        &local("DummyPayment"),
        &[Value::Object(method)],
    ))
}

#[test]
fn testAllTypesOfAUnionAreTriedWhenCollectingErrors() {
    let serializer = reflection_json_serializer();
    let deserialize = |data: &str, context: &Context| {
        serializer.deserialize(&Value::from(data), &local("DummyPayment"), "json", context)
    };
    let mut objects = collect_errors();
    objects.insert(JsonDecode::ASSOCIATIVE, Value::Bool(false));

    let card = deserialize(r#"{"method":{"number":"42"}}"#, &collect_errors()).unwrap();
    assert_equals(payment("DummyCard", "42"), &card);
    for context in [collect_errors(), objects] {
        let transfer = deserialize(r#"{"method":{"iban":"GB1"}}"#, &context).unwrap();
        assert_equals(payment("DummyTransfer", "GB1"), &transfer);
    }

    let e = expect_error(
        deserialize(r#"{"method":{"iban":1}}"#, &collect_errors()),
        "PartialDenormalizationException",
        None,
    );
    assert_eq!(vec!["method.number"], partial_paths(&e));
}

#[test]
fn testCollectDenormalizationErrorsWithUnionConstructorTypes() {
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs::default())],
        vec![json()],
    );

    let th = expect_error(
        serializer.deserialize(
            &Value::from("{}"),
            &fixture("DummyWithUnion"),
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(
        expected(&[
            (
                "null",
                &["int", "float"],
                "value",
                true,
                "Failed to create object because the class misses the \"value\" property."
            ),
            (
                "null",
                &["string", "int"],
                "value2",
                true,
                "Failed to create object because the class misses the \"value2\" property."
            ),
        ]),
        partial_errors(&th)
    );
}

/// currentType, useMessageForUser, message of each error.
fn short_errors(error: &Error) -> Vec<(Option<String>, bool, String)> {
    partial_errors(error)
        .into_iter()
        .map(|(current, _, _, user, message)| (current, user, message))
        .collect()
}

fn enum_serializer(args: ObjectNormalizerArgs) -> Arc<Serializer> {
    new_serializer(
        vec![Arc::new(BackedEnumNormalizer), object_normalizer(args)],
        vec![json()],
    )
}

#[test]
fn testCollectDenormalizationErrorsWithEnumConstructor() {
    let serializer = enum_serializer(ObjectNormalizerArgs::default());

    let th = expect_error(
        serializer.deserialize(
            &Value::from("{\"invalid\": \"GET\"}"),
            &fixture("DummyObjectWithEnumConstructor"),
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(
        vec![(
            Some("null".to_owned()),
            true,
            "Failed to create object because the class misses the \"get\" property.".to_owned()
        )],
        short_errors(&th)
    );
}

#[test]
fn testCollectDenormalizationErrorsWithWrongPropertyWithoutConstruct() {
    let serializer = enum_serializer(ObjectNormalizerArgs {
        class_metadata_factory: Some(attribute_factory()),
        property_type_extractor: Some(reflection_extractor()),
        ..ObjectNormalizerArgs::default()
    });

    let e = expect_error(
        serializer.deserialize(
            &Value::from("{\"get\": \"POST\"}"),
            &fixture("DummyObjectWithEnumProperty"),
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(
        vec![(
            Some("string".to_owned()),
            true,
            "The data must be one of the following values: \"GET\", \"OPTIONS\"".to_owned()
        )],
        short_errors(&e)
    );
}

#[test]
fn testCollectDenormalizationErrorsWithWrongEnumOnConstructor() {
    let serializer = enum_serializer(ObjectNormalizerArgs::default());

    let e = expect_error(
        serializer.deserialize(
            &Value::from("{\"get\": \"POST\"}"),
            &fixture("DummyObjectWithEnumConstructor"),
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    let rows: Vec<_> = partial_errors(&e)
        .into_iter()
        .map(|(current, _, path, user, message)| (current, path, user, message))
        .collect();
    assert_eq!(
        vec![(
            Some("string".to_owned()),
            Some("get".to_owned()),
            true,
            "The data must be one of the following values: \"GET\", \"OPTIONS\"".to_owned()
        )],
        rows
    );
}

/// `createSupportingNormalizer($instances)`; the counts are checked by
/// [`assert_instances`].
fn supporting_normalizer() -> Arc<Stub> {
    Arc::new(Stub {
        class: "MockObject_DummyNormalizer",
        denormalizer: true,
        supported_types: vec![(local("Model"), Some(true))],
        supports_normalization: Some(Box::new(|_: &Value| true)),
        normalized: php_array!["foo" => "bar"].into(),
        supports_denormalization: Some(Box::new(|_: &Value, _: &str| true)),
        denormalized: declared::value(&local("Model"), &[]),
        ..Stub::normalizer()
    })
}

#[track_caller]
fn assert_instances(instances: usize, normalizer: &Stub) {
    assert_eq!(
        2 * instances,
        Stub::calls(&normalizer.get_supported_types_calls)
    );
    assert_eq!(
        instances,
        Stub::calls(&normalizer.supports_normalization_calls)
    );
    assert_eq!(
        instances,
        Stub::calls(&normalizer.supports_denormalization_calls)
    );
}

fn with_shared_key(normalizers: Vec<Component>, key: Option<&str>) -> Arc<Serializer> {
    declared::declare();
    Serializer::with_shared_cache_key(normalizers, vec![], PhpArray::new(), key).unwrap()
}

/// `$serializer->normalize(new Model())` and
/// `$serializer->denormalize('foo', Model::class)`.
fn round_trip(serializer: &Serializer) -> (Value, Value) {
    let model = local("Model");
    (
        serializer
            .normalize(&declared::value(&model, &[]), None, &ctx())
            .unwrap(),
        serializer
            .denormalize("foo".into(), &model, None, &ctx())
            .unwrap(),
    )
}

#[test]
fn testSerializersCreatedWithTheSameSharedCacheKeyShareWhichNormalizersSupportWhichTypes() {
    let key =
        "testSerializersCreatedWithTheSameSharedCacheKeyShareWhichNormalizersSupportWhichTypes";
    let normalizer = supporting_normalizer();

    round_trip(&with_shared_key(vec![normalizer.clone()], Some(key)));

    let (data, model) = round_trip(&with_shared_key(vec![normalizer.clone()], Some(key)));

    assert_eq!(Value::from(php_array!["foo" => "bar"]), data);
    assert_eq!(local("Model"), model.as_object().unwrap().class());
    assert_instances(1, &normalizer);
}

#[test]
fn testSerializersCreatedWithDifferentSharedCacheKeysDoNotShare() {
    let normalizer = supporting_normalizer();

    for key in [
        "testSerializersCreatedWithDifferentSharedCacheKeysDoNotShare1",
        "testSerializersCreatedWithDifferentSharedCacheKeysDoNotShare2",
    ] {
        round_trip(&with_shared_key(vec![normalizer.clone()], Some(key)));
    }

    assert_instances(2, &normalizer);
}

#[test]
fn testSerializersCreatedWithTheSameSharedCacheKeyButOtherNormalizersDoNotShare() {
    let key = Some("testSerializersCreatedWithTheSameSharedCacheKeyButOtherNormalizersDoNotShare");
    let date = |date: &str| Value::new_object(DateTimeImmutable::new(date, None).unwrap());

    let serializer = with_shared_key(vec![Arc::new(DateTimeNormalizer::default())], key);
    serializer.normalize(&date("now"), None, &ctx()).unwrap();
    serializer
        .denormalize(
            "2026-10-25T00:00:00+00:00".into(),
            "DateTimeImmutable",
            None,
            &ctx(),
        )
        .unwrap();

    let serializer = with_shared_key(
        vec![
            Arc::new(DateTimeZoneNormalizer),
            Arc::new(DateTimeNormalizer::new(&php_array![FORMAT_KEY => "Y"])),
        ],
        key,
    );

    assert_eq!(
        Value::from("2026"),
        serializer
            .normalize(&date("2026-10-25"), None, &ctx())
            .unwrap()
    );
    assert_equals(
        date("2026-01-01"),
        &serializer
            .denormalize(
                "2026".into(),
                "DateTimeImmutable",
                None,
                &php_array![FORMAT_KEY => "!Y"],
            )
            .unwrap(),
    );
}

#[test]
fn testSerializersCreatedWithoutSharedCacheKeyDoNotShare() {
    let normalizer = supporting_normalizer();

    for _ in 0..2 {
        round_trip(&with_shared_key(vec![normalizer.clone()], None));
    }

    assert_instances(2, &normalizer);
}

#[test]
fn testPartialDenormalizationWithMissingConstructorTypes() {
    let json_data = "{\"one\": \"one string\", \"three\": \"three string\"}";

    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            property_type_extractor: Some(reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    );
    let class = fixture("Php80WithOptionalConstructorParameter");

    let th = expect_error(
        serializer.deserialize(&Value::from(json_data), &class, "json", &collect_errors()),
        "PartialDenormalizationException",
        None,
    );

    let object = partial_data(&th).as_object().unwrap();
    assert!(object.instance_of(&class));

    assert_eq!(Value::from("one string"), declared::get(object, "one"));
    assert!(object.property_store().unwrap().get("two").is_none());
    assert_eq!(Value::from("three string"), declared::get(object, "three"));

    assert_eq!(
        expected(&[(
            "null",
            &["string"],
            "two",
            true,
            "Failed to create object because the class misses the \"two\" property."
        )]),
        partial_errors(&th)
    );
}

fn uid_object_serializer(encoders: Vec<Component>, default_context: Context) -> Arc<Serializer> {
    declared::declare();
    fixtures::declare_uid();
    Serializer::new(
        vec![
            Arc::new(UidNormalizer::default()),
            object_normalizer(ObjectNormalizerArgs::default()),
        ],
        encoders,
        default_context,
    )
    .unwrap()
}

#[test]
fn testPartialDenormalizationWithInvalidVariadicParameter() {
    let serializer = uid_object_serializer(vec![json()], PhpArray::new());
    expect_error(
        serializer.deserialize(
            &Value::from("{\"variadic\": [\"a random string\"]}"),
            &fixture("DummyWithVariadicParameter"),
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );
}

fn variadic_data() -> Value {
    php_array!["variadic" => php_array!["a random string"]].into()
}

#[test]
fn testCollectDenormalizationErrorsDefaultContext() {
    let serializer = uid_object_serializer(Vec::new(), collect_errors());
    expect_error(
        serializer.denormalize(
            variadic_data(),
            &fixture("DummyWithVariadicParameter"),
            None,
            &ctx(),
        ),
        "PartialDenormalizationException",
        None,
    );
}

#[rstest]
#[case::false_in_context(PhpArray::new(), php_array![COLLECT_DENORMALIZATION_ERRORS => false])]
#[case::false_in_default_context(php_array![COLLECT_DENORMALIZATION_ERRORS => false], PhpArray::new())]
#[case::false_in_context_overrides_true_in_default_context(
    php_array![COLLECT_DENORMALIZATION_ERRORS => true],
    php_array![COLLECT_DENORMALIZATION_ERRORS => false]
)]
fn testCollectDenormalizationErrorsDisabled(
    #[case] default_context: Context,
    #[case] context: Context,
) {
    let serializer = uid_object_serializer(Vec::new(), default_context);
    let error = expect_error(
        serializer.denormalize(
            variadic_data(),
            &fixture("DummyWithVariadicParameter"),
            None,
            &context,
        ),
        "NotNormalizableValueException",
        None,
    );
    assert!(error.partial().is_none());
}

#[test]
fn testDenormalizationFailsWithMultipleErrorsInDefaultContext() {
    declared::declare();
    let serializer = Serializer::new(
        vec![
            Arc::new(DateTimeNormalizer::default()),
            object_normalizer(ObjectNormalizerArgs::default()),
        ],
        Vec::new(),
        collect_errors(),
    )
    .unwrap();

    let data: Value = php_array!["date" => "", "unknown" => Value::Null].into();

    let e = expect_error(
        serializer.denormalize(
            data,
            &local("DummyEntityWithStringAndDateTime"),
            None,
            &ctx(),
        ),
        "PartialDenormalizationException",
        None,
    );
    assert_eq!(
        2,
        partial_errors(&e).len(),
        "Expected two denormalization errors"
    );

    assert_eq!(
        expected(&[
            (
                "null",
                &["string"],
                "bar",
                true,
                "Failed to create object because the class misses the \"bar\" property."
            ),
            (
                "string",
                &["string"],
                "date",
                true,
                "The data is either not an string, an empty string, or null; you should pass a string that can be parsed with the passed format or a valid DateTime string."
            ),
        ]),
        partial_errors(&e)
    );
}

/// `$classStringDenormalizer` of
/// testCollectDenormalizationErrorsCapturesConstructorTypeError: a class
/// name denormalizes to a new object of that class.
#[derive(Debug)]
struct ClassStringDenormalizer;

impl SupportedTypesInterface for ClassStringDenormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![("*".to_owned(), Some(false))]
    }
}

impl DenormalizerInterface for ClassStringDenormalizer {
    fn denormalize(&self, data: Value, _: &str, _: Option<&str>, _: &Context) -> Result<Value> {
        let class = data
            .as_string()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        declared::try_new(&class, &[])
            .map(Value::Object)
            .map_err(Error::php)
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        _: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        Ok(data
            .as_string()
            .is_some_and(|s| php2rs_rustfony_serializer::php::class_exists(&s.to_string_lossy())))
    }
}

impl SerializerComponent for ClassStringDenormalizer {
    fn debug_type(&self) -> String {
        declared::anonymous(FILE, 1789)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

#[test]
fn testCollectDenormalizationErrorsCapturesConstructorTypeError() {
    let serializer = new_serializer(
        vec![
            Arc::new(ClassStringDenormalizer),
            object_normalizer(ObjectNormalizerArgs::default()),
        ],
        Vec::new(),
    );

    let target = fixture("DummyWithObjectConstructor");
    let other_class = PHP74_FULL;

    let e = expect_error(
        serializer.denormalize(
            php_array!["nested" => other_class].into(),
            &target,
            None,
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );
    let captured_from_type_error: Vec<&Error> = e
        .partial()
        .unwrap()
        .not_normalizable_errors
        .iter()
        .filter(|error| error.get_previous().is_some_and(|p| p.is_a("TypeError")))
        .collect();
    assert_eq!(
        1,
        captured_from_type_error.len(),
        "Constructor TypeError must be captured exactly once as a NotNormalizableValueException."
    );
    let n = captured_from_type_error[0]
        .not_normalizable_value()
        .unwrap();
    assert!(!n.use_message_for_user);
    assert_eq!(Some(vec!["unknown".to_owned()]), n.expected_types);
}

/// `$nameConverter` of testCollectDenormalizationErrorsDoNotAffectCacheKey:
/// keeps the names, and records the `cache_key` of each denormalization.
#[derive(Debug, Default)]
struct CacheKeyRecordingNameConverter {
    cache_keys: std::sync::Mutex<Vec<Value>>,
}

impl NameConverterInterface for CacheKeyRecordingNameConverter {
    fn normalize(
        &self,
        property_name: &str,
        _: Option<&str>,
        _: Option<&str>,
        _: &Context,
    ) -> Result<String> {
        Ok(property_name.to_owned())
    }

    fn denormalize(
        &self,
        property_name: &str,
        _: Option<&str>,
        _: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        self.cache_keys.lock().unwrap().push(
            context
                .get(&"cache_key".into())
                .cloned()
                .unwrap_or(Value::Null),
        );
        Ok(property_name.to_owned())
    }
}

#[test]
fn testCollectDenormalizationErrorsDoNotAffectCacheKey() {
    let name_converter = Arc::new(CacheKeyRecordingNameConverter::default());

    let serializer = new_serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            object_normalizer(ObjectNormalizerArgs {
                name_converter: Some(name_converter.clone()),
                property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
                ..ObjectNormalizerArgs::default()
            }),
        ],
        vec![json()],
    );

    let e = expect_error(
        serializer.deserialize(
            &Value::from("[{\"value\": \"foo\"}, {\"value\": \"bar\"}]"),
            &format!("{}[]", fixture("DummyNullableInt")),
            "json",
            &php_array![
                COLLECT_DENORMALIZATION_ERRORS => true,
                EXCLUDE_FROM_CACHE_KEY => php_array!["deserialization_path"],
            ],
        ),
        "PartialDenormalizationException",
        None,
    );
    assert_eq!(2, partial_errors(&e).len());

    let cache_keys = name_converter.cache_keys.lock().unwrap();
    assert_eq!(2, cache_keys.len());
    assert_eq!(cache_keys[0], cache_keys[1]);
}

fn union_serializer(with_factory: bool) -> Arc<Serializer> {
    let factory = provided_factory(with_factory);
    new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            class_metadata_factory: factory
                .map(|factory| factory as Arc<dyn ClassMetadataFactoryInterface>),
            property_type_extractor: Some(phpdoc_reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    )
}

#[test]
fn testNestedUnionTypesDeserializable() {
    let mut expected = Value::Null;
    for _ in 0..5 {
        let object = declared::new(&local("DummyNestedUnionB"), &[]);
        write(&object, "child", expected);
        write(&object, "v", Value::from("x"));
        expected = Value::Object(object);
    }
    let object = declared::new(&local("DummyNestedUnionA"), &[]);
    write(&object, "child", expected);

    let actual = union_serializer(false)
        .deserialize(
            &Value::from(format!(
                "{{\"child\":{}null{}}}",
                "{\"child\":".repeat(5),
                ",\"v\":\"x\"}".repeat(5)
            )),
            &local("DummyNestedUnionA"),
            "json",
            &ctx(),
        )
        .unwrap();

    assert_equals(Value::Object(object), &actual);
}

fn nest(end: &str) -> String {
    format!("{}null{}", "{\"child\":".repeat(14), end.repeat(14))
}

fn extra_message() -> String {
    format!(
        "Extra attributes are not allowed (\"{}extra\" is unknown).",
        "child.".repeat(13)
    )
}

/// `provideDeeplyNestedUnionTypes()`.
#[rstest]
#[case::no_type_accepts_the_values(
    nest(",\"v\":[]}"),
    ctx(),
    "NotNormalizableValueException",
    format!(
        "The type of the \"v\" attribute for class \"{}\" must be one of \"string\" (\"array\" given).",
        local("DummyNestedUnionB")
    )
)]
#[case::extra_attribute(
    nest(",\"extra\":1}"),
    php_array![ALLOW_EXTRA_ATTRIBUTES => false],
    "ExtraAttributesException",
    extra_message()
)]
#[case::extra_attribute_when_collecting_errors(
    nest(",\"extra\":1}"),
    php_array![ALLOW_EXTRA_ATTRIBUTES => false, COLLECT_DENORMALIZATION_ERRORS => true],
    "ExtraAttributesException",
    extra_message()
)]
#[case::the_second_type_accepts_the_values(
    format!("{{\"child\":{}}}", nest(",\"v\":\"x\"}")),
    ctx(),
    "NotNormalizableValueException",
    format!(
        "The type of the \"v\" attribute for class \"{}\" must be one of \"int\" (\"string\" given).",
        local("DummyNestedUnionA")
    )
)]
fn testDeeplyNestedUnionTypesAreNotDenormalizedForEachTypeOfEachLevel(
    #[case] json: String,
    #[case] context: Context,
    #[case] expected_exception: &str,
    #[case] expected_message: String,
) {
    let serializer = union_serializer(true);
    NESTED_UNION_INSTANCES.set(0);

    let error = expect_error(
        serializer.deserialize(
            &Value::from(json),
            &local("DummyNestedUnionA"),
            "json",
            &context,
        ),
        expected_exception,
        None,
    );

    assert_eq!(expected_message, error.message);
    let instances = NESTED_UNION_INSTANCES.get();
    assert!((1..1000).contains(&instances), "{instances} instances");
}

#[test]
fn testDeeplyNestedListsOfUnionTypesAreNotDenormalizedForEachTypeOfEachLevel() {
    let serializer = new_serializer(
        vec![object_normalizer(ObjectNormalizerArgs {
            property_type_extractor: Some(phpdoc_reflection_extractor()),
            ..ObjectNormalizerArgs::default()
        })],
        vec![json()],
    );
    NESTED_UNION_INSTANCES.set(0);
    let class = local("DummyNestedUnionListA");
    let data = "{\"items\":[".repeat(8) + &"],\"v\":[]}".repeat(8);

    let error = expect_error(
        deserialize(&serializer, &data, &class),
        "NotNormalizableValueException",
        None,
    );

    assert_eq!(
        format!(
            "The type of the \"items\" attribute for class \"{class}\" must be one of \"array\" (\"array\" given)."
        ),
        error.message
    );
    let instances = NESTED_UNION_INSTANCES.get();
    assert!((1..1000).contains(&instances), "{instances} instances");
}

/// `__construct(public DummyATypeForUnion $a, public int $pN)` of the
/// class whose name ends with N.
fn construct_large_union_member(
    this: &declared::This<'_>,
    args: &[Value],
) -> std::result::Result<Value, Thrown> {
    let object = this.object();
    let number = object
        .class()
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .to_owned();
    this.set("a", args[0].clone())?;
    this.set(&format!("p{number}"), args[1].clone())?;
    Ok(Value::Null)
}

#[test]
fn testUnionTypeWithManyTypesDeserializable() {
    let member = local("DummyATypeForUnion");
    let property = |class: &str, name: &str, ty: &str| {
        declared::declared_property(class, name, Visibility::Public, Some(ty))
    };
    let types: Vec<String> = (0..20)
        .map(|i| {
            let class = local(&format!("DummyTypeForLargeUnion{i}"));
            let info = ClassInfo::new(&class)
                .property(property(&class, "a", &member))
                .property(property(&class, &format!("p{i}"), "int"))
                .method(declared::signature(
                    &class,
                    &format!("__construct({member} a, int p{i})"),
                ));
            declared::define(
                info,
                &[("__construct", construct_large_union_member)],
                ClassAttributes::default(),
            );
            class
        })
        .collect();
    let union = local("DummyLargeUnion");
    declared::define(
        ClassInfo::new(&union).property(property(&union, "v", &types.join("|"))),
        &[],
        ClassAttributes::default(),
    );

    let actual = union_serializer(false)
        .deserialize(
            &Value::from("{\"v\":{\"a\":{\"a\":1},\"p19\":1}}"),
            &union,
            "json",
            &ctx(),
        )
        .unwrap();

    let value = declared::get(actual.as_object().unwrap(), "v");
    assert_eq!(types[19], value.as_object().unwrap().class());
}

#[test]
fn testCollectExtraAttributesErrorsDoNotAffectCacheKey() {
    let name_converter = Arc::new(CacheKeyRecordingNameConverter::default());
    let serializer = new_serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            object_normalizer(ObjectNormalizerArgs {
                class_metadata_factory: Some(attribute_factory()),
                name_converter: Some(name_converter.clone()),
                property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
                ..ObjectNormalizerArgs::default()
            }),
        ],
        vec![json()],
    );

    let e = expect_error(
        serializer.deserialize(
            &Value::from("[{\"foo\": 1}, {\"foo\": 2}]"),
            &format!("{}[]", fixture("DummyNullableInt")),
            "json",
            &collect_extra(),
        ),
        "PartialDenormalizationException",
        None,
    );
    assert!(e.partial().unwrap().extra_attributes_error.is_some());

    let cache_keys = name_converter.cache_keys.lock().unwrap();
    assert_eq!(2, cache_keys.len());
    assert_eq!(cache_keys[0], cache_keys[1]);
}

/// `[ALLOW_EXTRA_ATTRIBUTES => false, COLLECT_EXTRA_ATTRIBUTES_ERRORS =>
/// true]`.
fn collect_extra() -> Context {
    php_array![ALLOW_EXTRA_ATTRIBUTES => false, COLLECT_EXTRA_ATTRIBUTES_ERRORS => true]
}

/// `$e->getExtraAttributesError()->getExtraAttributes()`.
fn partial_extra_attributes(error: &Error) -> &[String] {
    error
        .partial()
        .and_then(|partial| partial.extra_attributes_error.as_ref())
        .and_then(Error::get_extra_attributes)
        .expect("extra attributes")
}

/// `$e->getPath()` of each error.
fn partial_paths(error: &Error) -> Vec<String> {
    partial_errors(error)
        .into_iter()
        .map(|(_, _, path, _, _)| path.expect("a path"))
        .collect()
}

/// The item denormalizer of the variadic test, which refuses every item.
#[derive(Debug, Default)]
struct RefusingItemDenormalizer {
    calls: AtomicUsize,
}

impl SupportedTypesInterface for RefusingItemDenormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![("*".to_owned(), Some(false))]
    }
}

impl DenormalizerInterface for RefusingItemDenormalizer {
    fn denormalize(&self, data: Value, _: &str, _: Option<&str>, _: &Context) -> Result<Value> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(Error::for_unexpected_data_type(
            "Invalid item.",
            &data,
            &["string"],
            None,
            false,
        ))
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        Ok(ty != fixture("DummyWithVariadicParameter"))
    }
}

impl SerializerComponent for RefusingItemDenormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface@anonymous".to_owned()
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

#[test]
fn testPartialDenormalizationStopsOnceEnoughErrorsAreCollectedForVariadicParameter() {
    let item_denormalizer = Arc::new(RefusingItemDenormalizer::default());
    let serializer = new_serializer(
        vec![
            item_denormalizer.clone(),
            object_normalizer(ObjectNormalizerArgs::default()),
        ],
        Vec::new(),
    );

    expect_error(
        serializer.denormalize(
            php_array!["variadic" => PhpArray::list(vec![Value::from("a"); 10])].into(),
            &fixture("DummyWithVariadicParameter"),
            None,
            &php_array![
                COLLECT_DENORMALIZATION_ERRORS => true,
                "_max_collected_denormalization_errors" => 3,
            ],
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(3, item_denormalizer.calls.load(Ordering::SeqCst));
}

/// `new Serializer([new ArrayDenormalizer(), new ObjectNormalizer(...)])`
/// with a `ReflectionExtractor`.
fn reflection_serializer(with_factory: bool) -> Arc<Serializer> {
    new_serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            object_normalizer(ObjectNormalizerArgs {
                class_metadata_factory: provided_factory(with_factory)
                    .map(|factory| factory as Arc<dyn ClassMetadataFactoryInterface>),
                property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
                ..ObjectNormalizerArgs::default()
            }),
        ],
        Vec::new(),
    )
}

/// `$item` in `child` of a copy of it, `$levels` times.
fn chain(item: &PhpArray, levels: usize) -> Value {
    let mut data = item.clone();
    for _ in 0..levels {
        let mut parent = item.clone();
        parent.insert("child", Value::Array(data));
        data = parent;
    }
    data.into()
}

#[test]
fn testPartialDenormalizationStopsOnceEnoughErrorsAreCollectedForNestedObjects() {
    let error = expect_error(
        reflection_serializer(false).denormalize(
            chain(&php_array!["value" => "a"], 10),
            &local("NestedObjectDummy"),
            None,
            &php_array![
                COLLECT_DENORMALIZATION_ERRORS => true,
                "_max_collected_denormalization_errors" => 3,
            ],
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(
        vec!["value", "child.value", "child.child.value"],
        partial_paths(&error)
    );
}

#[test]
fn testPartialDenormalizationStopsAfter50ErrorsByDefault() {
    let error = expect_error(
        reflection_serializer(false).denormalize(
            PhpArray::list(vec![Value::Array(PhpArray::new()); 100]).into(),
            &format!("{}[]", local("NestedObjectDummy")),
            None,
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    let paths = partial_paths(&error);
    assert_eq!(50, paths.len());
    assert_eq!("[49].value", paths[49]);
}

#[test]
fn testExtraAttributesCollectionStopsAfter50ErrorsByDefault() {
    let item = Value::Array(php_array!["value" => 1, "extra" => 1]);
    let error = expect_error(
        reflection_serializer(true).denormalize(
            PhpArray::list(vec![item; 100]).into(),
            &format!("{}[]", local("NestedObjectDummy")),
            None,
            &collect_extra(),
        ),
        "PartialDenormalizationException",
        None,
    );

    let extra_attributes = partial_extra_attributes(&error);
    assert_eq!(50, extra_attributes.len());
    assert_eq!("[49].extra", extra_attributes[49]);
}

#[rstest]
fn testExtraAttributesCollectionStopsBeforeRequiredConstructorArguments(
    #[values(false, true)] collect_not_normalizable: bool,
) {
    let serializer = new_serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            object_normalizer(ObjectNormalizerArgs {
                class_metadata_factory: Some(attribute_factory()),
                property_type_extractor: Some(phpdoc_reflection_extractor()),
                ..ObjectNormalizerArgs::default()
            }),
        ],
        Vec::new(),
    );
    let item = Value::Array(php_array!["value" => 1, "extra" => 1]);
    let mut context = collect_extra();
    if collect_not_normalizable {
        context.insert(COLLECT_DENORMALIZATION_ERRORS, Value::Bool(true));
    }

    let error = expect_error(
        serializer.denormalize(
            php_array!["lines" => PhpArray::list(vec![item; 60]), "reference" => "r"].into(),
            &local("ListBeforeRequiredArgumentDummy"),
            None,
            &context,
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(Vec::<ErrorRow>::new(), partial_errors(&error));
    assert_eq!(50, partial_extra_attributes(&error).len());
}

#[test]
fn testExtraAttributesCollectionStopsForObjectsNestedThroughProperties() {
    let error = expect_error(
        reflection_serializer(true).denormalize(
            chain(&php_array!["extra" => 1, "value" => 1], 100),
            &local("PropertyChainDummy"),
            None,
            &collect_extra(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(50, partial_extra_attributes(&error).len());
}

/// `provideRecursiveConstructorClasses()`.
#[rstest]
#[case(
    "RecursiveConstructorDummy",
    "{\"children\":[],\"name\":\"leaf\"}",
    ("{\"children\":[", "],\"name\":[]}"),
    (0..10).rev().map(|i| format!("{}name", "children[0].".repeat(i))).collect()
)]
#[case(
    "RecursiveVariadicConstructorDummy",
    "{\"name\":\"leaf\",\"children\":[]}",
    ("{\"name\":[],\"children\":[", "]}"),
    (0..10).map(|i| format!("{}name", "children.".repeat(i))).collect()
)]
fn testPartialDenormalizationDoesNotDenormalizeConstructorArgumentsTwice(
    #[case] class: &str,
    #[case] leaf: &str,
    #[case] (before, after): (&str, &str),
    #[case] expected_paths: Vec<String>,
) {
    let class = fixture(class);
    let json_data = format!("{}{leaf}{}", before.repeat(10), after.repeat(10));
    let serializer = new_serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            object_normalizer(ObjectNormalizerArgs {
                property_type_extractor: Some(phpdoc_reflection_extractor()),
                ..ObjectNormalizerArgs::default()
            }),
        ],
        vec![json()],
    );
    CONSTRUCTED.set(0);

    let error = expect_error(
        serializer.deserialize(&Value::from(json_data), &class, "json", &collect_errors()),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(1, CONSTRUCTED.get());

    let mut object = partial_data(&error).clone();
    for _ in 0..10 {
        let children = {
            let object = object.as_object().unwrap();
            assert_eq!(class, object.class());
            declared::get(object, "children")
        };
        let children = children.as_array().unwrap();
        assert_eq!(1, children.len());
        object = children.get(&Key::Int(0)).unwrap().clone();
    }
    assert_eq!(
        Value::from("leaf"),
        declared::get(object.as_object().unwrap(), "name")
    );
    assert_eq!(expected_paths, partial_paths(&error));
}

#[test]
fn testPartialDenormalizationDoesNotDenormalizeFailedConstructorArgumentsAgain() {
    // each list fails at its last key, after the nested object it holds
    let json_data = (0..10).fold(
        r#"{"children":[],"name":"leaf"}"#.to_owned(),
        |json_data, _| format!(r#"{{"children":{{"0":{json_data},"key":null}},"name":[]}}"#),
    );
    let serializer = new_serializer(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            object_normalizer(ObjectNormalizerArgs {
                property_type_extractor: Some(phpdoc_reflection_extractor()),
                ..ObjectNormalizerArgs::default()
            }),
        ],
        vec![json()],
    );
    CONSTRUCTED.set(0);

    let e = expect_error(
        serializer.deserialize(
            &Value::from(json_data),
            &fixture("RecursiveListConstructorDummy"),
            "json",
            &collect_errors(),
        ),
        "PartialDenormalizationException",
        None,
    );

    assert_eq!(1, CONSTRUCTED.get());
    let data = partial_data(&e).as_object().unwrap();
    assert_eq!(Value::Null, declared::get(data, "children"));
    assert_eq!(Value::Null, declared::get(data, "name"));
    let expected_paths: Vec<String> = (0..10)
        .rev()
        .flat_map(|depth| {
            let parent = "children[0].".repeat(depth);
            [format!("{parent}children[key]"), format!("{parent}name")]
        })
        .collect();
    assert_eq!(expected_paths, partial_paths(&e));
}
