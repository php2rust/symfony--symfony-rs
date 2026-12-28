//! AbstractNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/AbstractNormalizerTest.php Tests/Fixtures/AbstractNormalizerDummy.php Tests/Fixtures/StaticConstructorNormalizer.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, ParameterInfo, engine};
use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::encoder::JsonEncoder;
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::mapping::factory::ClassMetadataFactoryInterface;
use php2rs_rustfony_serializer::mapping::{AttributeMetadata, ClassMetadata};
use php2rs_rustfony_serializer::name_converter::NameConverterInterface;
use php2rs_rustfony_serializer::normalizer::abstract_normalizer::{
    ATTRIBUTES, AbstractNormalizer, AllowedAttributes, ENABLE_DEFAULT_GROUPS, GROUPS,
    IGNORED_GROUPS, NormalizerBehavior, REQUIRE_ALL_PROPERTIES, names,
};
use php2rs_rustfony_serializer::normalizer::abstract_object_normalizer::{
    self as object_fns, AbstractObjectNormalizer, ObjectNormalizerBehavior,
};
use php2rs_rustfony_serializer::normalizer::{
    DenormalizerInterface, GetSetMethodNormalizer, GetSetMethodNormalizerArgs, NormalizerInterface,
    ObjectNormalizer, ObjectNormalizerArgs, PropertyNormalizer, PropertyNormalizerArgs,
    SupportedTypes, SupportedTypesInterface,
};
use php2rs_rustfony_serializer::{
    ClassOrObject, Component, Context, Error, Link, Result, Serializer, SerializerInterface,
};
use rstest::rstest;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};
use symfony_type_info::class_table::{self, ClassKind};

use crate::declared::{self, assert_equals};
use crate::fixtures;
use crate::normalizer::support::{ctx, expect_error};

fn fixture(name: &str) -> String {
    declared::fixture(name)
}

/// `$this->classMetadata`: a stub whose `getMetadataFor()` returns the
/// metadata a test gives it.
#[derive(Debug)]
struct MetadataStub(Arc<ClassMetadata>);

impl ClassMetadataFactoryInterface for MetadataStub {
    fn get_metadata_for(&self, _: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        Ok(self.0.clone())
    }

    fn has_metadata_for(&self, _: ClassOrObject<'_>) -> bool {
        false
    }
}

/// `AbstractNormalizerDummy`: an `AbstractNormalizer` that makes
/// `getAllowedAttributes()` public.
struct AbstractNormalizerDummy {
    base: AbstractNormalizer,
}

impl AbstractNormalizerDummy {
    /// `new AbstractNormalizerDummy($this->classMetadata)`, its stub
    /// answering `$classMetadata`.
    fn new(class_metadata: ClassMetadata) -> Self {
        let factory: Arc<dyn ClassMetadataFactoryInterface> =
            Arc::new(MetadataStub(Arc::new(class_metadata)));
        Self {
            base: AbstractNormalizer::new(Some(factory), None, &PhpArray::new()).unwrap(),
        }
    }

    fn allowed(&self, groups: impl Into<Value>) -> AllowedAttributes {
        self.allowed_with(&php_array![GROUPS => groups.into()])
    }

    fn allowed_with(&self, context: &PhpArray) -> AllowedAttributes {
        self.get_allowed_attributes(ClassOrObject::Class("c"), context)
            .unwrap()
    }

    /// `getAllowedAttributes('c', $context, true)`.
    fn allowed_names(&self, context: &PhpArray) -> Vec<String> {
        names(&self.allowed_with(context)).expect("a list")
    }
}

impl NormalizerBehavior for AbstractNormalizerDummy {
    fn abstract_normalizer(&self) -> &AbstractNormalizer {
        &self.base
    }

    fn static_class(&self) -> &'static str {
        "Symfony\\Component\\Serializer\\Tests\\Fixtures\\AbstractNormalizerDummy"
    }
}

/// The `ClassMetadata('c')` with `a1` (no group), `a2` (`test`), `a3`
/// (`other`) and `a4` (`test`, `other`, `ignore`).
fn grouped_metadata() -> (ClassMetadata, [AttributeMetadata; 4]) {
    let mut class_metadata = ClassMetadata::new("c", None);
    let a1 = AttributeMetadata::new("a1");
    let mut a2 = AttributeMetadata::new("a2");
    a2.add_group("test");
    let mut a3 = AttributeMetadata::new("a3");
    a3.add_group("other");
    let mut a4 = AttributeMetadata::new("a4");
    a4.add_group("test");
    a4.add_group("other");
    a4.add_group("ignore");
    for attribute in [&a1, &a2, &a3, &a4] {
        class_metadata.add_attribute_metadata(attribute.clone());
    }
    (class_metadata, [a1, a2, a3, a4])
}

#[test]
fn testGetAllowedAttributesAsString() {
    let (class_metadata, _) = grouped_metadata();
    let normalizer = AbstractNormalizerDummy::new(class_metadata);

    let as_strings = |groups: &str| names(&normalizer.allowed(php_array![groups]));
    assert_eq!(
        Some(vec!["a2".to_owned(), "a4".to_owned()]),
        as_strings("test")
    );
    assert_eq!(
        Some(vec!["a3".to_owned(), "a4".to_owned()]),
        as_strings("other")
    );
    assert_eq!(
        Some(vec![
            "a1".to_owned(),
            "a2".to_owned(),
            "a3".to_owned(),
            "a4".to_owned()
        ]),
        as_strings("*")
    );

    let ignored = php_array!["ignore"];
    assert_eq!(
        vec!["a2"],
        normalizer.allowed_names(
            &php_array![GROUPS => php_array!["test"], IGNORED_GROUPS => ignored.clone()]
        )
    );
    assert_eq!(
        vec!["a1", "a2", "a3"],
        normalizer.allowed_names(
            &php_array![GROUPS => php_array!["*"], IGNORED_GROUPS => ignored.clone()]
        )
    );
    assert_eq!(
        vec!["a1", "a2", "a3"],
        normalizer.allowed_names(&php_array![IGNORED_GROUPS => ignored])
    );
}

/// `ClassMetadata('c')` with the attributes and the group of each.
fn metadata_with_groups(attributes: &[(&str, Option<&str>)]) -> ClassMetadata {
    let mut class_metadata = ClassMetadata::new("c", None);
    for (name, group) in attributes {
        let mut attribute = AttributeMetadata::new(name);
        if let Some(group) = group {
            attribute.add_group(group);
        }
        class_metadata.add_attribute_metadata(attribute);
    }
    class_metadata
}

#[test]
fn testIgnoringTheDefaultGroupExcludesUngroupedAttributesWhenDefaultGroupsAreEnabled() {
    let normalizer =
        AbstractNormalizerDummy::new(metadata_with_groups(&[("a1", None), ("a2", Some("g"))]));

    let ignored = || php_array!["Default"];
    // the synthesized groups count for exclusion too: a1 belongs to them, a2 keeps its own group;
    // without explicit groups every non-ignored attribute stays allowed
    for context in [
        php_array![ENABLE_DEFAULT_GROUPS => true, IGNORED_GROUPS => ignored(), GROUPS => php_array!["g"]],
        php_array![ENABLE_DEFAULT_GROUPS => true, IGNORED_GROUPS => ignored()],
        php_array![ENABLE_DEFAULT_GROUPS => true, IGNORED_GROUPS => ignored(), GROUPS => php_array!["*"]],
    ] {
        assert_eq!(vec!["a2"], normalizer.allowed_names(&context));
    }
}

#[test]
fn testGetAllowedAttributesWithDefaultGroupsAndCustomGroups() {
    let normalizer = AbstractNormalizerDummy::new(metadata_with_groups(&[
        ("a1", None),
        ("a2", Some("g")),
        ("a3", Some("other")),
    ]));

    for (expected, groups) in [
        (vec!["a1", "a2"], php_array!["Default", "g"]),
        (vec!["a1", "a2"], php_array!["c", "g"]),
        (vec!["a2"], php_array!["g"]),
    ] {
        assert_eq!(
            expected,
            normalizer.allowed_names(&php_array![ENABLE_DEFAULT_GROUPS => true, GROUPS => groups])
        );
    }
}

#[test]
fn testGetAllowedAttributesWithWildcardGroupAndNoMetadata() {
    let normalizer = AbstractNormalizerDummy::new(ClassMetadata::new("c", None));
    assert_eq!(None, normalizer.allowed(php_array!["*"]));
}

#[test]
fn testGetAllowedAttributesAsObjects() {
    let (class_metadata, [a1, a2, a3, a4]) = grouped_metadata();
    let normalizer = AbstractNormalizerDummy::new(class_metadata);

    assert_eq!(
        Some(vec![a2.clone(), a4.clone()]),
        normalizer.allowed(php_array!["test"])
    );
    assert_eq!(
        Some(vec![a2.clone(), a4.clone()]),
        normalizer.allowed("test")
    );
    assert_eq!(
        Some(vec![a3.clone(), a4.clone()]),
        normalizer.allowed(php_array!["other"])
    );
    assert_eq!(
        Some(vec![a1.clone(), a2.clone(), a3.clone(), a4]),
        normalizer.allowed(php_array!["*"])
    );
    assert_eq!(
        Some(vec![a1, a2, a3]),
        normalizer.allowed_with(&php_array![IGNORED_GROUPS => php_array!["ignore"]])
    );
}

/// `StaticConstructorNormalizer`: its objects' public properties, and
/// `StaticConstructorDummy::create()` as the constructor.
struct StaticConstructorNormalizer {
    inner: AbstractObjectNormalizer,
}

impl StaticConstructorNormalizer {
    fn new() -> Self {
        Self {
            inner: AbstractObjectNormalizer::new(None, None, None, None, None, &PhpArray::new())
                .unwrap(),
        }
    }
}

impl NormalizerBehavior for StaticConstructorNormalizer {
    fn abstract_normalizer(&self) -> &AbstractNormalizer {
        &self.inner.base
    }

    fn static_class(&self) -> &'static str {
        "Symfony\\Component\\Serializer\\Tests\\Fixtures\\StaticConstructorNormalizer"
    }

    fn get_allowed_attributes(
        &self,
        class_or_object: ClassOrObject<'_>,
        context: &Context,
    ) -> Result<AllowedAttributes> {
        object_fns::get_allowed_attributes(self, class_or_object, context)
    }

    fn get_constructor(
        &self,
        _: &mut PhpArray,
        class: &str,
        _: &mut Context,
        reflection_class: &ClassInfo,
        _: &AllowedAttributes,
    ) -> Result<Option<MethodInfo>> {
        if php2rs_rustfony_serializer::php::is_a(class, &fixture("StaticConstructorDummy")) {
            return Ok(reflection_class.get_method("create").cloned());
        }
        Ok(reflection_class.constructor().cloned())
    }

    fn instantiate_object(
        &self,
        data: &mut PhpArray,
        class: &str,
        context: &mut Context,
        reflection_class: &ClassInfo,
        allowed_attributes: &AllowedAttributes,
        format: Option<&str>,
    ) -> Result<Object> {
        object_fns::instantiate_object(
            self,
            data,
            class,
            context,
            reflection_class,
            allowed_attributes,
            format,
        )
    }
}

impl ObjectNormalizerBehavior for StaticConstructorNormalizer {
    fn abstract_object_normalizer(&self) -> &AbstractObjectNormalizer {
        &self.inner
    }

    fn extract_attributes(
        &self,
        object: &Object,
        _: Option<&str>,
        _: &Context,
    ) -> Result<Vec<String>> {
        Ok(object
            .properties()
            .keys()
            .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
            .collect())
    }

    fn get_attribute_value(
        &self,
        object: &Object,
        attribute: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<Value> {
        engine::read_property(object, attribute).map_err(Error::php)
    }

    fn set_attribute_value(
        &self,
        object: &Object,
        attribute: &str,
        value: Value,
        _: Option<&str>,
        _: &Context,
    ) -> Result<()> {
        engine::write_property(object, attribute, value).map_err(Error::php)
    }
}

impl SupportedTypesInterface for StaticConstructorNormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![(fixture("StaticConstructorDummy"), None)]
    }
}

impl DenormalizerInterface for StaticConstructorNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        object_fns::denormalize(self, data, ty, format, context)
    }

    fn supports_denormalization(
        &self,
        _: &Value,
        ty: &str,
        _: Option<&str>,
        _: &Context,
    ) -> Result<bool> {
        object_fns::supports_denormalization(self, ty)
    }
}

#[test]
fn testObjectWithStaticConstructor() {
    declared::declare();
    let normalizer = StaticConstructorNormalizer::new();
    let dummy = normalizer
        .denormalize(
            Value::Array(php_array!["foo" => "baz"]),
            &fixture("StaticConstructorDummy"),
            None,
            &ctx(),
        )
        .unwrap();

    let dummy = dummy.as_object().expect("an object");
    assert!(dummy.instance_of(&fixture("StaticConstructorDummy")));
    assert_equals("baz", &declared::get(dummy, "quz"));
    assert_eq!(Value::Null, declared::get(dummy, "foo"));
}

fn object_normalizer() -> ObjectNormalizer {
    declared::declare();
    ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()
}

fn get_foo(normalizer: &ObjectNormalizer, data: PhpArray, class: &str) -> Value {
    let dummy = normalizer
        .denormalize(Value::Array(data), &fixture(class), None, &ctx())
        .unwrap();
    declared::call(dummy.as_object().expect("an object"), "getFoo", &[])
}

#[test]
fn testObjectWithNullableConstructorArgument() {
    let foo = get_foo(
        &object_normalizer(),
        php_array!["foo" => Value::Null],
        "NullableOptionalConstructorArgumentDummy",
    );
    assert_eq!(Value::Null, foo);
}

#[test]
fn testObjectWithNullableConstructorArgumentWithoutInput() {
    let foo = get_foo(
        &object_normalizer(),
        PhpArray::new(),
        "NullableOptionalConstructorArgumentDummy",
    );
    assert_eq!(Value::Null, foo);
}

#[test]
fn testObjectWithNullableNonOptionalConstructorArgument() {
    let foo = get_foo(
        &object_normalizer(),
        php_array!["foo" => Value::Null],
        "NullableConstructorArgumentDummy",
    );
    assert_eq!(Value::Null, foo);
}

#[test]
fn testObjectWithNullableNonOptionalConstructorArgumentWithoutInput() {
    let foo = get_foo(
        &object_normalizer(),
        PhpArray::new(),
        "NullableConstructorArgumentDummy",
    );
    assert_eq!(Value::Null, foo);
}

#[test]
fn testObjectWithNullableNonOptionalConstructorArgumentWithoutInputAndRequireAllProperties() {
    let normalizer = object_normalizer();
    expect_error(
        normalizer.denormalize(
            Value::Array(PhpArray::new()),
            &fixture("NullableConstructorArgumentDummy"),
            None,
            &php_array![REQUIRE_ALL_PROPERTIES => true],
        ),
        "MissingConstructorArgumentsException",
        None,
    );
}

/// The anonymous `NameConverterInterface` of
/// `getNormalizerWithCustomNameConverter()`: `ucfirst()` to normalize,
/// `lcfirst()` to denormalize.
#[derive(Debug)]
struct UcfirstNameConverter;

fn with_first(name: &str, upper: bool) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        let first = if upper {
            first.to_ascii_uppercase()
        } else {
            first.to_ascii_lowercase()
        };
        std::iter::once(first).chain(chars).collect()
    })
}

impl NameConverterInterface for UcfirstNameConverter {
    fn normalize(
        &self,
        name: &str,
        _: Option<&str>,
        _: Option<&str>,
        _: &Context,
    ) -> Result<String> {
        Ok(with_first(name, true))
    }

    fn denormalize(
        &self,
        name: &str,
        _: Option<&str>,
        _: Option<&str>,
        _: &Context,
    ) -> Result<String> {
        Ok(with_first(name, false))
    }
}

/// The normalizers of `getNormalizer()` (0 to 3) and
/// `getNormalizerWithCustomNameConverter()` (4 and 5).
fn normalizer(case: usize) -> Component {
    declared::declare();
    let extractor = || -> Arc<PhpDocExtractor> { Arc::new(PhpDocExtractor::default()) };
    let converter = || -> Arc<dyn NameConverterInterface> { Arc::new(UcfirstNameConverter) };
    match case {
        0 => Arc::new(PropertyNormalizer::new(PropertyNormalizerArgs::default()).unwrap()),
        1 => Arc::new(
            PropertyNormalizer::new(PropertyNormalizerArgs {
                property_type_extractor: Some(extractor()),
                ..PropertyNormalizerArgs::default()
            })
            .unwrap(),
        ),
        2 => Arc::new(ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()),
        3 => Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs {
                property_type_extractor: Some(extractor()),
                ..ObjectNormalizerArgs::default()
            })
            .unwrap(),
        ),
        4 => Arc::new(
            PropertyNormalizer::new(PropertyNormalizerArgs {
                name_converter: Some(converter()),
                property_type_extractor: Some(extractor()),
                ..PropertyNormalizerArgs::default()
            })
            .unwrap(),
        ),
        _ => Arc::new(
            ObjectNormalizer::new(ObjectNormalizerArgs {
                name_converter: Some(converter()),
                property_type_extractor: Some(extractor()),
                ..ObjectNormalizerArgs::default()
            })
            .unwrap(),
        ),
    }
}

/// A `Dummy` with its four properties set.
fn dummy(values: [&str; 4]) -> Value {
    let dummy = fixtures::new_dummy();
    for (name, value) in ["foo", "bar", "baz", "qux"].into_iter().zip(values) {
        engine::write_property(&dummy, name, Value::from(value)).unwrap();
    }
    Value::Object(dummy)
}

/// `new Serializer([$normalizer], [new JsonEncoder()])`, set as the
/// normalizer's serializer.
fn json_serializer(normalizer: &Component) -> Arc<Serializer> {
    let serializer = Serializer::new(
        vec![normalizer.clone()],
        vec![Arc::new(JsonEncoder::default())],
        PhpArray::new(),
    )
    .unwrap();
    let component: Component = serializer.clone();
    normalizer
        .as_serializer_aware()
        .expect("serializer aware")
        .set_serializer(Link::Strong(component));
    serializer
}

fn json_decode(data: &[u8]) -> Value {
    php2rs_compatibility_tools::value::json::decode_assoc(data, 512, false).unwrap()
}

fn denormalize(normalizer: &Component, data: Value, class: &str) -> Value {
    normalizer
        .as_denormalizer()
        .expect("a denormalizer")
        .denormalize(data, class, None, &ctx())
        .unwrap()
}

#[track_caller]
fn assert_two_dummies(dummy: &Value) {
    let class = fixture("VariadicConstructorTypedArgsDummy");
    let dummy = dummy.as_object().expect("an object");
    assert!(dummy.instance_of(&class));
    let Value::Array(items) = declared::call(dummy, "getFoo", &[]) else {
        panic!("getFoo() returns an array");
    };
    assert_eq!(2, items.len());
    for item in items.values() {
        assert!(
            item.as_object()
                .is_some_and(|o| o.instance_of(&fixture("Dummy")))
        );
    }
}

#[rstest]
fn testObjectWithVariadicConstructorTypedArguments(#[values(0, 1, 2, 3, 4, 5)] case: usize) {
    let normalizer = normalizer(case);
    let d1 = dummy(["Foo", "Bar", "Baz", "Quz"]);
    let d2 = dummy(["FOO", "BAR", "BAZ", "QUZ"]);
    let class = fixture("VariadicConstructorTypedArgsDummy");
    let obj = declared::value(&class, &[d1, d2]);
    let serializer = json_serializer(&normalizer);

    let data = serializer.serialize(&obj, "json", &ctx()).unwrap();
    let dummy = denormalize(&normalizer, json_decode(data.as_bytes()), &class);
    assert_two_dummies(&dummy);

    let dummy = serializer
        .deserialize(&Value::String(data), &class, "json", &ctx())
        .unwrap();
    assert_two_dummies(&dummy);
}

#[rstest]
fn testVariadicSerializationWithPreservingKeys(#[values(0, 1, 2, 3)] case: usize) {
    let normalizer = normalizer(case);
    let d1 = dummy(["Foo", "Bar", "Baz", "Quz"]);
    let d2 = dummy(["FOO", "BAR", "BAZ", "QUZ"]);
    let arr = php_array!["d1" => d1, "d2" => d2];
    let class = fixture("VariadicConstructorTypedArgsDummy");
    // `new VariadicConstructorTypedArgsDummy(...$arr)`: the variadic
    // parameter collects the named arguments with their keys, and the
    // constructor stores them in `$this->foo`
    let obj = declared::new(&class, &[]);
    obj.property_store()
        .expect("a declared object")
        .set("foo", Value::Array(arr.clone()));
    let serializer = json_serializer(&normalizer);

    let data = serializer
        .serialize(&Value::Object(obj), "json", &ctx())
        .unwrap();
    assert_eq!(
        "{\"foo\":{\"d1\":{\"foo\":\"Foo\",\"bar\":\"Bar\",\"baz\":\"Baz\",\"qux\":\"Quz\"},\"d2\":{\"foo\":\"FOO\",\"bar\":\"BAR\",\"baz\":\"BAZ\",\"qux\":\"QUZ\"}}}",
        data.to_string_lossy()
    );

    let dummy = denormalize(&normalizer, json_decode(data.as_bytes()), &class);
    let dummy = dummy.as_object().expect("an object");
    assert!(dummy.instance_of(&class));
    assert_equals(Value::Array(arr), &declared::call(dummy, "getFoo", &[]));
}

#[test]
fn testVariadicConstructorDenormalization() {
    let empty = || php_array!["foo" => Value::Null, "bar" => Value::Null, "baz" => Value::Null, "qux" => Value::Null];
    let data = php_array![
        "foo" => "woo",
        "baz" => php_array![empty(), empty()],
    ];
    let normalizer: Component = Arc::new(object_normalizer());
    let serializer =
        Serializer::new(vec![normalizer.clone()], Vec::new(), PhpArray::new()).unwrap();
    let component: Component = serializer;
    normalizer
        .as_serializer_aware()
        .expect("serializer aware")
        .set_serializer(Link::Strong(component));

    let class = fixture("DummyWithWithVariadicParameterConstructor");
    let expected = declared::value(
        &class,
        &[
            Value::from("woo"),
            Value::Int(1),
            Value::Object(fixtures::new_dummy()),
            Value::Object(fixtures::new_dummy()),
        ],
    );
    let actual = denormalize(&normalizer, Value::Array(data), &class);
    assert_equals(expected, &actual);
}

#[test]
fn testIgnore() {
    declared::declare();
    let class = fixture("Attributes\\IgnoreDummy");
    let mut class_metadata = ClassMetadata::new(&class, None);
    let mut attribute_metadata = AttributeMetadata::new("ignored1");
    attribute_metadata.set_ignore(true);
    class_metadata.add_attribute_metadata(attribute_metadata);
    let factory: Arc<dyn ClassMetadataFactoryInterface> =
        Arc::new(MetadataStub(Arc::new(class_metadata)));

    let dummy = declared::new(&class, &[]);
    engine::write_property(&dummy, "ignored1", Value::from("hello")).unwrap();

    let normalizer = PropertyNormalizer::new(PropertyNormalizerArgs {
        class_metadata_factory: Some(factory),
        ..PropertyNormalizerArgs::default()
    })
    .unwrap();
    assert_eq!(
        Value::Array(PhpArray::new()),
        normalizer
            .normalize(&Value::Object(dummy), None, &ctx())
            .unwrap()
    );
}

#[test]
fn testDenormalizeWhenObjectNotInstantiable() {
    let normalizer = object_normalizer();
    expect_error(
        normalizer.denormalize(Value::from("{}"), &fixture("UnitEnumDummy"), None, &ctx()),
        "NotNormalizableValueException",
        None,
    );
}

#[test]
fn testNestedAttributesInDefaultContext() {
    declared::declare();
    let normalizer: Component = Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
            default_context: php_array![
                ATTRIBUTES => php_array![0 => "bar", "inner" => php_array!["foo"]]
            ],
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    );
    let serializer = Serializer::new(vec![normalizer], vec![], PhpArray::new()).unwrap();
    let outer_class = declared::class("Normalizer\\Features\\ObjectOuter");
    let write = |object: &Object, name: &str, value: &str| {
        engine::write_property(object, name, Value::from(value)).unwrap();
    };

    let inner = declared::new(&declared::class("Normalizer\\Features\\ObjectInner"), &[]);
    write(&inner, "foo", "innerFoo");
    write(&inner, "bar", "innerBar");

    let outer = declared::new(&outer_class, &[]);
    write(&outer, "foo", "foo");
    write(&outer, "bar", "bar");
    declared::call(&outer, "setInner", &[Value::Object(inner)]);

    assert_equals(
        php_array!["bar" => "bar", "inner" => php_array!["foo" => "innerFoo"]],
        &serializer
            .normalize(&Value::Object(outer), None, &ctx())
            .unwrap(),
    );

    let outer = serializer
        .denormalize(
            php_array![
                "foo" => "foo",
                "bar" => "bar",
                "inner" => php_array!["foo" => "innerFoo", "bar" => "innerBar"],
            ]
            .into(),
            &outer_class,
            None,
            &ctx(),
        )
        .unwrap();
    let outer = outer.as_object().unwrap();

    assert_eq!(Value::Null, declared::get(outer, "foo"));
    assert_eq!(Value::from("bar"), declared::get(outer, "bar"));
    let inner = declared::call(outer, "getInner", &[]);
    let inner = inner.as_object().unwrap();
    assert_eq!(Value::from("innerFoo"), declared::get(inner, "foo"));
    assert_eq!(Value::Null, declared::get(inner, "bar"));
}

const FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\File";
const UPLOADED_FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\UploadedFile";

/// The file classes, as far as the class table does not have them.
fn declare_file_classes() {
    declared::declare();
    let constructor = |parameters: &[(&str, &str)]| {
        parameters
            .iter()
            .fold(MethodInfo::new("__construct"), |method, (name, ty)| {
                method.parameter(ParameterInfo::new(name).typed(ty))
            })
    };
    for (class, parents, parameters) in [
        ("SplFileInfo", &[][..], &[("filename", "string")][..]),
        ("SplFileObject", &["SplFileInfo"], &[("filename", "string")]),
        (FILE, &["SplFileInfo"], &[("path", "string")]),
        (
            UPLOADED_FILE,
            &[FILE, "SplFileInfo"],
            &[
                ("path", "string"),
                ("originalName", "string"),
                ("test", "bool"),
            ],
        ),
    ] {
        if !class_table::class_exists(class) {
            let mut info = ClassInfo::new(class).method(constructor(parameters));
            info.parents = parents.iter().map(|&parent| parent.to_owned()).collect();
            class_table::declare(info, ClassKind::Class);
        }
    }
}

/// `provideFileObjectsFromData()`.
#[rstest]
#[case::object_uploaded_file("object", UPLOADED_FILE)]
#[case::object_file("object", FILE)]
#[case::object_spl_file_info("object", "SplFileInfo")]
#[case::object_spl_file_object("object", "SplFileObject")]
#[case::get_set_uploaded_file("get_set", UPLOADED_FILE)]
#[case::get_set_file("get_set", FILE)]
#[case::get_set_spl_file_info("get_set", "SplFileInfo")]
#[case::get_set_spl_file_object("get_set", "SplFileObject")]
// the other file classes have no properties, so PropertyNormalizer doesn't support them
#[case::property_uploaded_file("property", UPLOADED_FILE)]
fn testDenormalizeFileObjectFromData(#[case] normalizer: &str, #[case] ty: &str) {
    declare_file_classes();
    let file = file!();
    let data = match ty {
        UPLOADED_FILE => php_array!["path" => file, "originalName" => "test.gif", "test" => true],
        FILE => php_array!["path" => file],
        _ => php_array!["filename" => file],
    };
    let normalizer: Component = match normalizer {
        "object" => Arc::new(object_normalizer()),
        "get_set" => {
            Arc::new(GetSetMethodNormalizer::new(GetSetMethodNormalizerArgs::default()).unwrap())
        }
        _ => Arc::new(PropertyNormalizer::new(PropertyNormalizerArgs::default()).unwrap()),
    };

    // PHP's serializer asks supportsDenormalization() first; the class table
    // has no accessors for these classes, so the normalizer is called here
    let error = expect_error(
        normalizer.as_denormalizer().unwrap().denormalize(
            data.into(),
            ty,
            None,
            &php_array!["deserialization_path" => "file"],
        ),
        "NotNormalizableValueException",
        None,
    );
    let Class::NotNormalizableValue(error) = error.class else {
        panic!("a NotNormalizableValueException");
    };
    assert_eq!(Some(vec![ty.to_owned()]), error.expected_types);
    assert_eq!(Some("file".to_owned()), error.path);
    assert!(error.use_message_for_user);
}

#[test]
fn testDenormalizeNestedFileObjectFromData() {
    declare_file_classes();
    let serializer =
        Serializer::new(vec![Arc::new(object_normalizer())], vec![], PhpArray::new()).unwrap();

    expect_error(
        serializer.denormalize(
            php_array![
                "file" => php_array!["path" => file!(), "originalName" => "test.gif", "test" => true]
            ]
            .into(),
            &fixture("DummyWithUploadedFile"),
            None,
            &ctx(),
        ),
        "NotNormalizableValueException",
        Some(&format!(
            "Data expected to be an instance of \"{UPLOADED_FILE}\" (\"array\" given)."
        )),
    );
}

#[test]
fn testDenormalizeSplFileObjectFromDataDoesNotOpenTheFile() {
    declare_file_classes();
    let file = std::env::temp_dir().join(format!("sf_serializer_{}", std::process::id()));
    std::fs::write(&file, "content").unwrap();
    let serializer =
        Serializer::new(vec![Arc::new(object_normalizer())], vec![], PhpArray::new()).unwrap();

    let result = serializer.denormalize(
        php_array!["filename" => file.to_str().unwrap(), "mode" => "w"].into(),
        "SplFileObject",
        None,
        &ctx(),
    );
    let content = std::fs::read(&file).unwrap();
    std::fs::remove_file(&file).unwrap();

    expect_error(result, "NotNormalizableValueException", None);
    assert_eq!(b"content".as_slice(), content);
}
