//! GetSetMethodNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/GetSetMethodNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::mapping::ClassDiscriminatorFromClassMetadata;
use php2rs_rustfony_serializer::mapping::factory::ClassMetadataFactory;
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::name_converter::{
    CamelCaseToSnakeCaseNameConverter, MetadataAwareNameConverter, NameConverterInterface,
};
use php2rs_rustfony_serializer::normalizer::get_set_method_normalizer::setter_accessible_cache_keys;
use php2rs_rustfony_serializer::normalizer::{
    ArrayDenormalizer, DenormalizerInterface, GetSetMethodNormalizer, GetSetMethodNormalizerArgs,
    NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use php2rs_rustfony_serializer::{
    Component, Context, Link, Result, Serializer, SerializerAwareInterface, SerializerComponent,
};
use rstest::rstest;
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};

use super::object_normalizer_test::StdClassNormalizer;
use crate::declared::{self, assert_equals};
use crate::normalizer::features::{
    cacheable_object_attributes, callbacks, circular_reference, constructor_arguments, filter_bool,
    groups, ignored_attributes, max_depth, object_to_populate, skip_uninitialized_values,
    type_enforcement,
};
use crate::normalizer::stubs;
use crate::normalizer::support::{expect_error, serializer};

/// `Tests\Normalizer\$name::class`, a class the test file declares.
fn local(name: &str) -> String {
    declared::class(&format!("Normalizer\\{name}"))
}

fn features(name: &str) -> String {
    declared::class(&format!("Normalizer\\Features\\{name}"))
}

/// `Tests/Fixtures/ScalarNormalizer.php`.
#[derive(Debug)]
struct ScalarNormalizer;

impl SupportedTypesInterface for ScalarNormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![
            ("native-boolean".to_owned(), Some(true)),
            ("native-integer".to_owned(), Some(true)),
            ("native-string".to_owned(), Some(true)),
        ]
    }
}

impl NormalizerInterface for ScalarNormalizer {
    fn normalize(&self, object: &Value, _: Option<&str>, _: &Context) -> Result<Value> {
        let data = php2rs_compatibility_tools::value::ops::to_string(object)
            .map_err(php2rs_rustfony_serializer::Error::php)?;
        Ok(Value::from(data.to_string_lossy().to_ascii_uppercase()))
    }

    fn supports_normalization(&self, data: &Value, _: Option<&str>, _: &Context) -> Result<bool> {
        Ok(matches!(
            data,
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
        ))
    }
}

impl SerializerComponent for ScalarNormalizer {
    fn debug_type(&self) -> String {
        declared::fixture("ScalarNormalizer")
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

fn new_normalizer(args: GetSetMethodNormalizerArgs) -> Arc<GetSetMethodNormalizer> {
    declared::declare();
    Arc::new(GetSetMethodNormalizer::new(args).unwrap())
}

/// `createNormalizer($defaultContext)`: the normalizer and the serializer
/// that holds it with `StdClassNormalizer` after it.
fn create_normalizer(default_context: PhpArray) -> (Arc<GetSetMethodNormalizer>, Arc<Serializer>) {
    let normalizer = new_normalizer(GetSetMethodNormalizerArgs {
        default_context,
        ..GetSetMethodNormalizerArgs::default()
    });
    let component: Component = normalizer.clone();
    let serializer = Serializer::new(
        vec![component, Arc::new(StdClassNormalizer)],
        vec![],
        PhpArray::new(),
    )
    .unwrap();
    normalizer.set_serializer(Link::Weak(Arc::downgrade(
        &(serializer.clone() as Component),
    )));
    (normalizer, serializer)
}

/// `setUp()`.
fn normalizer() -> (Arc<GetSetMethodNormalizer>, Arc<Serializer>) {
    create_normalizer(PhpArray::new())
}

fn class_metadata_factory() -> Arc<ClassMetadataFactory> {
    Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )))
}

fn discriminator_normalizer() -> Arc<GetSetMethodNormalizer> {
    let factory = class_metadata_factory();
    new_normalizer(GetSetMethodNormalizerArgs {
        class_metadata_factory: Some(factory.clone()),
        class_discriminator_resolver: Some(Arc::new(ClassDiscriminatorFromClassMetadata::new(
            factory,
        ))),
        ..GetSetMethodNormalizerArgs::default()
    })
}

fn call(object: &Value, method: &str) -> Value {
    declared::call(object.as_object().unwrap(), method, &[])
}

fn set(object: &php2rs_compatibility_tools::value::Object, method: &str, value: impl Into<Value>) {
    declared::call(object, method, &[value.into()]);
}

fn norm(normalizer: &GetSetMethodNormalizer, data: &Value, format: Option<&str>) -> Value {
    normalizer
        .normalize(data, format, &PhpArray::new())
        .unwrap()
}

fn denorm(
    normalizer: &GetSetMethodNormalizer,
    data: impl Into<Value>,
    ty: &str,
    format: Option<&str>,
) -> Value {
    normalizer
        .denormalize(data.into(), ty, format, &PhpArray::new())
        .unwrap()
}

fn supports_normalization(normalizer: &GetSetMethodNormalizer, data: &Value) -> bool {
    normalizer
        .supports_normalization(data, None, &PhpArray::new())
        .unwrap()
}

fn supports_denormalization(normalizer: &GetSetMethodNormalizer, data: &Value, ty: &str) -> bool {
    normalizer
        .supports_denormalization(data, ty, None, &PhpArray::new())
        .unwrap()
}

fn std_class(properties: PhpArray) -> Value {
    StdClass::object(properties)
}

#[test]
fn testInterface() {
    let (normalizer, _serializer) = normalizer();
    let component: Component = normalizer;
    assert!(component.as_normalizer().is_some());
    assert!(component.as_denormalizer().is_some());
}

#[test]
fn testNormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::new(&local("GetSetDummy"), &[]);
    let object = std_class(PhpArray::new());
    set(&obj, "setFoo", "foo");
    set(&obj, "setBar", "bar");
    set(&obj, "setBaz", true);
    set(&obj, "setCamelCase", "camelcase");
    set(&obj, "setObject", object);

    assert_equals(
        php_array![
            "foo" => "foo",
            "bar" => "bar",
            "baz" => true,
            "fooBar" => "foobar",
            "camelCase" => "camelcase",
            "object" => "string_object",
        ],
        &norm(&normalizer, &Value::Object(obj), Some("any")),
    );
}

#[test]
fn testNormalizeWithoutSerializer() {
    let obj = declared::new(&local("GetSetDummy"), &[]);
    set(&obj, "setFoo", "foo");
    set(&obj, "setBar", "bar");
    set(&obj, "setBaz", true);
    set(&obj, "setCamelCase", "camelcase");

    let normalizer = new_normalizer(GetSetMethodNormalizerArgs::default());

    assert_equals(
        php_array![
            "foo" => "foo",
            "bar" => "bar",
            "baz" => true,
            "fooBar" => "foobar",
            "camelCase" => "camelcase",
            "object" => Value::Null,
        ],
        &norm(&normalizer, &Value::Object(obj), Some("any")),
    );
}

#[test]
fn testDenormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo", "bar" => "bar", "baz" => true, "fooBar" => "foobar"],
        &local("GetSetDummy"),
        Some("any"),
    );
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &call(&obj, "getBar"));
    assert_eq!(Value::Bool(true), call(&obj, "isBaz"));
}

#[test]
fn testIgnoredAttributesInContext() {
    let (normalizer, _serializer) = normalizer();
    let ignored_attributes = php_array!["foo", "bar", "baz", "object"];
    let obj = declared::new(&local("GetSetDummy"), &[]);
    set(&obj, "setFoo", "foo");
    set(&obj, "setBar", "bar");
    set(&obj, "setCamelCase", true);
    assert_equals(
        php_array!["fooBar" => "foobar", "camelCase" => true],
        &normalizer
            .normalize(
                &Value::Object(obj),
                Some("any"),
                &php_array!["ignored_attributes" => ignored_attributes],
            )
            .unwrap(),
    );
}

#[test]
fn testDenormalizeWithObject() {
    let (normalizer, _serializer) = normalizer();
    let data = std_class(php_array!["foo" => "foo", "bar" => "bar", "fooBar" => "foobar"]);
    let obj = denorm(&normalizer, data, &local("GetSetDummy"), Some("any"));
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &call(&obj, "getBar"));
}

#[test]
fn testDenormalizeNull() {
    let (normalizer, _serializer) = normalizer();
    assert_equals(
        declared::value(&local("GetSetDummy"), &[]),
        &denorm(&normalizer, Value::Null, &local("GetSetDummy"), None),
    );
}

#[test]
fn testConstructorDenormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo", "bar" => "bar", "baz" => true, "fooBar" => "foobar"],
        &local("GetConstructorDummy"),
        Some("any"),
    );
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &call(&obj, "getBar"));
    assert_eq!(Value::Bool(true), call(&obj, "isBaz"));
}

#[test]
fn testConstructorDenormalizeWithNullArgument() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo", "bar" => Value::Null, "baz" => true],
        &local("GetConstructorDummy"),
        Some("any"),
    );
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_eq!(Value::Null, call(&obj, "getBar"));
    assert_eq!(Value::Bool(true), call(&obj, "isBaz"));
}

#[test]
fn testConstructorDenormalizeWithMissingOptionalArgument() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "test", "baz" => php_array![1, 2, 3]],
        &local("GetConstructorOptionalArgsDummy"),
        Some("any"),
    );
    assert_equals("test", &call(&obj, "getFoo"));
    assert_equals(PhpArray::new(), &call(&obj, "getBar"));
    assert_equals(php_array![1, 2, 3], &call(&obj, "getBaz"));
}

#[test]
fn testConstructorDenormalizeWithOptionalDefaultArgument() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["bar" => "test"],
        &local("GetConstructorArgsWithDefaultValueDummy"),
        Some("any"),
    );
    assert_equals(PhpArray::new(), &call(&obj, "getFoo"));
    assert_equals("test", &call(&obj, "getBar"));
}

#[test]
fn testConstructorDenormalizeWithVariadicArgument() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => php_array![1, 2, 3]],
        &declared::fixture("VariadicConstructorArgsDummy"),
        Some("any"),
    );
    assert_equals(php_array![1, 2, 3], &call(&obj, "getFoo"));
}

#[test]
fn testConstructorDenormalizeWithMissingVariadicArgument() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        PhpArray::new(),
        &declared::fixture("VariadicConstructorArgsDummy"),
        Some("any"),
    );
    assert_equals(PhpArray::new(), &call(&obj, "getFoo"));
}

#[test]
fn testConstructorWithObjectDenormalize() {
    let (normalizer, _serializer) = normalizer();
    let data =
        std_class(php_array!["foo" => "foo", "bar" => "bar", "baz" => true, "fooBar" => "foobar"]);
    let obj = denorm(
        &normalizer,
        data,
        &local("GetConstructorDummy"),
        Some("any"),
    );
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &call(&obj, "getBar"));
}

#[test]
fn testConstructorWArgWithPrivateMutator() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "bar"],
        &local("ObjectConstructorArgsWithPrivateMutatorDummy"),
        Some("any"),
    );
    assert_equals("bar", &call(&obj, "getFoo"));
}

// --- The feature traits' normalizers ---

fn get_set(args: GetSetMethodNormalizerArgs) -> Component {
    new_normalizer(args)
}

/// `$normalizer` with `new Serializer([$normalizer])` behind it.
fn with_serializer(normalizer: Component) -> Component {
    serializer(vec![normalizer.clone()]);
    normalizer
}

fn with_metadata_name_converter(
    property_type_extractor: Option<Arc<dyn symfony_property_info::PropertyTypeExtractor>>,
    default_context: PhpArray,
) -> GetSetMethodNormalizerArgs {
    let factory = class_metadata_factory();
    GetSetMethodNormalizerArgs {
        class_metadata_factory: Some(factory.clone()),
        name_converter: Some(Arc::new(MetadataAwareNameConverter::new(factory, None))),
        property_type_extractor,
        default_context,
        ..GetSetMethodNormalizerArgs::default()
    }
}

fn get_normalizer_for_callbacks_with_property_type_extractor() -> Component {
    get_set(with_metadata_name_converter(
        Some(callbacks::get_callback_property_type_extractor()),
        PhpArray::new(),
    ))
}

fn get_normalizer_for_callbacks() -> Component {
    get_set(with_metadata_name_converter(None, PhpArray::new()))
}

fn get_normalizer_for_circular_reference(default_context: PhpArray) -> Component {
    with_serializer(get_set(with_metadata_name_converter(None, default_context)))
}

fn get_self_referencing_model() -> Value {
    declared::value(&declared::fixture("CircularReferenceDummy"), &[])
}

fn get_denormalizer_for_construct_arguments() -> Component {
    with_serializer(get_set(with_metadata_name_converter(None, PhpArray::new())))
}

fn with_class_metadata_factory() -> GetSetMethodNormalizerArgs {
    GetSetMethodNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..GetSetMethodNormalizerArgs::default()
    }
}

fn get_normalizer_for_groups() -> Component {
    get_set(with_class_metadata_factory())
}

fn get_denormalizer_for_groups() -> Component {
    get_set(with_class_metadata_factory())
}

fn get_normalizer_for_filter_bool() -> Component {
    get_set(GetSetMethodNormalizerArgs::default())
}

fn get_normalizer_for_max_depth() -> Component {
    with_serializer(get_set(with_class_metadata_factory()))
}

fn with_php_doc_extractor() -> Component {
    with_serializer(get_set(GetSetMethodNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
        ..GetSetMethodNormalizerArgs::default()
    }))
}

fn get_denormalizer_for_object_to_populate() -> Component {
    with_php_doc_extractor()
}

fn get_denormalizer_for_type_enforcement() -> Component {
    let extractor = Arc::new(PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(PhpDocExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    ));
    let normalizer = get_set(GetSetMethodNormalizerArgs {
        property_type_extractor: Some(extractor),
        ..GetSetMethodNormalizerArgs::default()
    });
    serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        normalizer.clone(),
    ]);
    normalizer
}

fn get_normalizer_for_ignored_attributes() -> Component {
    with_php_doc_extractor()
}

fn get_denormalizer_for_ignored_attributes() -> Component {
    with_php_doc_extractor()
}

fn get_object_collection_with_expected_array() -> (Vec<Value>, Vec<PhpArray>) {
    let with_getters = features("TypedPropertiesObjectWithGetters");
    let second = declared::new(&with_getters, &[]);
    set(&second, "setUninitialized", "value2");
    (
        vec![declared::value(&with_getters, &[]), Value::Object(second)],
        vec![
            php_array!["initialized" => "value", "initialized2" => "value"],
            php_array!["unInitialized" => "value2", "initialized" => "value", "initialized2" => "value"],
        ],
    )
}

fn get_normalizer_for_cacheable_object_attributes_test() -> Component {
    get_set(GetSetMethodNormalizerArgs::default())
}

fn get_normalizer_for_skip_uninitialized_values() -> Component {
    get_set(with_class_metadata_factory())
}

// --- CacheableObjectAttributesTestTrait ---

#[test]
fn testObjectCollectionNormalization() {
    cacheable_object_attributes::test_object_collection_normalization(
        &get_normalizer_for_cacheable_object_attributes_test(),
        get_object_collection_with_expected_array(),
    );
}

#[test]
fn testReversedObjectCollectionNormalization() {
    cacheable_object_attributes::test_reversed_object_collection_normalization(
        &get_normalizer_for_cacheable_object_attributes_test(),
        get_object_collection_with_expected_array(),
    );
}

// --- CallbacksTestTrait ---

#[rstest]
#[case::change_a_string(0)]
#[case::null_an_item(1)]
#[case::format_a_date(2)]
#[case::collect_a_property(3)]
#[case::count_a_property(4)]
fn testNormalizeCallbacks(#[case] case: usize) {
    callbacks::test_normalize_callbacks(
        &get_normalizer_for_callbacks(),
        callbacks::provide_normalize_callbacks().swap_remove(case),
    );
}

#[rstest]
#[case::change_a_string(0)]
#[case::null_an_item(1)]
#[case::format_a_date(2)]
#[case::collect_a_property(3)]
#[case::count_a_property(4)]
fn testNormalizeCallbacksWithTypedProperty(#[case] case: usize) {
    callbacks::test_normalize_callbacks(
        &get_normalizer_for_callbacks_with_property_type_extractor(),
        callbacks::provide_normalize_callbacks().swap_remove(case),
    );
}

#[rstest]
#[case::change_a_string(0)]
#[case::null_an_item(1)]
#[case::format_a_date(2)]
#[case::collect_a_property(3)]
#[case::count_a_property(4)]
fn testNormalizeCallbacksWithNoConstructorArgument(#[case] case: usize) {
    callbacks::test_normalize_callbacks_with_no_constructor_argument(
        &get_normalizer_for_callbacks_with_property_type_extractor(),
        callbacks::provide_normalize_callbacks().swap_remove(case),
    );
}

#[rstest]
#[case::change_a_string(0)]
#[case::null_an_item(1)]
#[case::format_a_date(2)]
#[case::collect_a_property(3)]
#[case::count_a_property(4)]
fn testDenormalizeCallbacks(#[case] case: usize) {
    callbacks::test_denormalize_callbacks(
        &get_normalizer_for_callbacks(),
        callbacks::provide_denormalize_callbacks().swap_remove(case),
    );
}

#[rstest]
#[case::change_a_typed_string(0)]
#[case::null_an_typed_item(1)]
fn testDenormalizeCallbacksWithTypedProperty(#[case] case: usize) {
    callbacks::test_denormalize_callbacks_with_typed_property(
        &get_normalizer_for_callbacks_with_property_type_extractor(),
        callbacks::provider_denormalize_callbacks_with_typed_property().swap_remove(case),
    );
}

#[rstest]
#[case::change_a_typed_string(0)]
#[case::null_an_typed_item(1)]
fn testDenormalizeCallbacksWithNoConstructorArgument(#[case] case: usize) {
    callbacks::test_denormalize_callbacks_with_no_constructor_argument(
        &get_normalizer_for_callbacks_with_property_type_extractor(),
        callbacks::provider_denormalize_callbacks_with_typed_property().swap_remove(case),
    );
}

// --- CircularReferenceTestTrait ---

#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
fn testUnableToNormalizeCircularReference(#[case] case: usize) {
    let (default_context, context, limit) =
        circular_reference::provide_unable_to_normalize_circular_reference().swap_remove(case);
    circular_reference::test_unable_to_normalize_circular_reference(
        &get_normalizer_for_circular_reference(default_context),
        &get_self_referencing_model(),
        &context,
        limit,
    );
}

#[test]
fn testCircularReferenceHandler() {
    circular_reference::test_circular_reference_handler(
        &get_normalizer_for_circular_reference(PhpArray::new()),
        &get_self_referencing_model(),
    );
}

// --- ConstructorArgumentsTestTrait ---

#[test]
fn testDefaultConstructorArguments() {
    constructor_arguments::test_default_constructor_arguments(
        &get_denormalizer_for_construct_arguments(),
    );
}

#[test]
fn testMetadataAwareNameConvertorWithNotSerializedConstructorParameter() {
    constructor_arguments::test_metadata_aware_name_convertor_with_not_serialized_constructor_parameter(
        &get_denormalizer_for_construct_arguments(),
    );
}

#[test]
fn testConstructorWithMissingData() {
    constructor_arguments::test_constructor_with_missing_data(
        &get_denormalizer_for_construct_arguments(),
    );
}

#[test]
fn testExceptionsAreCollectedForConstructorWithMissingData() {
    constructor_arguments::test_exceptions_are_collected_for_constructor_with_missing_data(
        &get_denormalizer_for_construct_arguments(),
    );
}

// --- FilterBoolTestTrait ---

#[rstest]
#[case::default_value(None, None)]
#[case::n0(Some(false), Some("0"))]
#[case::false_(Some(false), Some("false"))]
#[case::no(Some(false), Some("no"))]
#[case::off(Some(false), Some("off"))]
#[case::n1(Some(true), Some("1"))]
#[case::true_(Some(true), Some("true"))]
#[case::yes(Some(true), Some("yes"))]
#[case::on(Some(true), Some("on"))]
fn testObjectWithBoolArguments(#[case] expected: Option<bool>, #[case] parameter: Option<&str>) {
    filter_bool::test_object_with_bool_arguments(
        &get_normalizer_for_filter_bool(),
        expected,
        parameter,
    );
}

// --- GroupsTestTrait ---

#[test]
fn testGroupsNormalize() {
    groups::test_groups_normalize(&get_normalizer_for_groups());
}

#[test]
fn testGroupsDenormalize() {
    groups::test_groups_denormalize(&get_denormalizer_for_groups());
}

#[test]
fn testNormalizeNoPropertyInGroup() {
    groups::test_normalize_no_property_in_group(&get_normalizer_for_groups());
}

#[test]
fn testNormalizeWithDefaultGroups() {
    groups::test_normalize_with_default_groups(&get_normalizer_for_groups());
}

#[test]
fn testNormalizeWithDefaultGroupsAndUngroupedProperty() {
    groups::test_normalize_with_default_groups_and_ungrouped_property(&get_normalizer_for_groups());
}

#[test]
fn testNormalizeWithDefaultGroupsAndCustomGroups() {
    groups::test_normalize_with_default_groups_and_custom_groups(&get_normalizer_for_groups());
}

#[test]
fn testNormalizeNestedObjectsWithDefaultGroupsAndCustomGroups() {
    groups::test_normalize_nested_objects_with_default_groups_and_custom_groups(
        &get_normalizer_for_groups(),
    );
}

// --- IgnoredAttributesTestTrait ---

#[test]
fn testIgnoredAttributesNormalize() {
    ignored_attributes::test_ignored_attributes_normalize(&get_normalizer_for_ignored_attributes());
}

#[test]
fn testIgnoredAttributesContextDenormalize() {
    ignored_attributes::test_ignored_attributes_context_denormalize(
        &get_denormalizer_for_ignored_attributes(),
    );
}

#[test]
fn testIgnoredAttributesContextDenormalizeCaseVariants() {
    ignored_attributes::test_ignored_attributes_context_denormalize_case_variants(
        &get_denormalizer_for_ignored_attributes(),
    );
}

#[test]
fn testIgnoredAttributesContextDenormalizeInherit() {
    ignored_attributes::test_ignored_attributes_context_denormalize_inherit(
        &get_denormalizer_for_ignored_attributes(),
    );
}

// --- MaxDepthTestTrait ---

#[test]
fn testMaxDepth() {
    max_depth::test_max_depth(&get_normalizer_for_max_depth());
}

#[test]
fn testMaxDepthWithSubclassInheritingMetadata() {
    max_depth::test_max_depth_with_subclass_inheriting_metadata(&get_normalizer_for_max_depth());
}

#[test]
fn testMaxDepthHandler() {
    max_depth::test_max_depth_handler(&get_normalizer_for_max_depth());
}

// --- ObjectToPopulateTestTrait ---

#[test]
fn testObjectToPopulate() {
    object_to_populate::test_object_to_populate(&get_denormalizer_for_object_to_populate());
}

#[test]
fn testObjectToPopulateWithProxy() {
    object_to_populate::test_object_to_populate_with_proxy(
        &get_denormalizer_for_object_to_populate(),
    );
}

#[test]
fn testDeepObjectToPopulate() {
    object_to_populate::test_deep_object_to_populate(&get_denormalizer_for_object_to_populate());
}

// --- SkipUninitializedValuesTestTrait ---

#[rstest]
#[case::passed_manually(0)]
#[case::using_default_context_value(1)]
fn testSkipUninitializedValues(#[case] case: usize) {
    skip_uninitialized_values::test_skip_uninitialized_values(
        &get_normalizer_for_skip_uninitialized_values(),
        &skip_uninitialized_values::skip_uninitialized_values_flag_provider()[case],
    );
}

#[test]
fn testWithoutSkipUninitializedValues() {
    skip_uninitialized_values::test_without_skip_uninitialized_values(
        &get_normalizer_for_skip_uninitialized_values(),
    );
}

// --- TypeEnforcementTestTrait ---

#[test]
fn testRejectInvalidType() {
    type_enforcement::test_reject_invalid_type(&get_denormalizer_for_type_enforcement());
}

#[test]
fn testDoNotRejectInvalidTypeOnDisableTypeEnforcementContextOption() {
    type_enforcement::test_do_not_reject_invalid_type_on_disable_type_enforcement_context_option(
        &get_denormalizer_for_type_enforcement(),
    );
}

// --- GetSetMethodNormalizerTest's own tests ---

fn with_name_converter(
    name_converter: Arc<dyn NameConverterInterface>,
) -> (Arc<GetSetMethodNormalizer>, Arc<Serializer>) {
    let (_, serializer) = normalizer();
    let normalizer = new_normalizer(GetSetMethodNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        name_converter: Some(name_converter),
        ..GetSetMethodNormalizerArgs::default()
    });
    normalizer.set_serializer(Link::Weak(Arc::downgrade(
        &(serializer.clone() as Component),
    )));
    (normalizer, serializer)
}

#[test]
fn testGroupsNormalizeWithNameConverter() {
    let (normalizer, _serializer) =
        with_name_converter(Arc::new(CamelCaseToSnakeCaseNameConverter::new(None, true)));
    let obj = declared::new(&declared::fixture("Attributes\\GroupDummy"), &[]);
    set(&obj, "setFooBar", "@dunglas");
    set(&obj, "setSymfony", "@coopTilleuls");
    set(&obj, "setCoopTilleuls", "les-tilleuls.coop");

    assert_equals(
        php_array!["bar" => Value::Null, "foo_bar" => "@dunglas", "symfony" => "@coopTilleuls"],
        &normalizer
            .normalize(
                &Value::Object(obj),
                None,
                &php_array!["groups" => php_array!["name_converter"]],
            )
            .unwrap(),
    );
}

#[test]
fn testGroupsDenormalizeWithNameConverter() {
    let (normalizer, _serializer) =
        with_name_converter(Arc::new(CamelCaseToSnakeCaseNameConverter::new(None, true)));
    let obj = declared::new(&declared::fixture("Attributes\\GroupDummy"), &[]);
    set(&obj, "setFooBar", "@dunglas");
    set(&obj, "setSymfony", "@coopTilleuls");

    assert_equals(
        Value::Object(obj),
        &normalizer
            .denormalize(
                php_array![
                    "bar" => Value::Null,
                    "foo_bar" => "@dunglas",
                    "symfony" => "@coopTilleuls",
                    "coop_tilleuls" => "les-tilleuls.coop",
                ]
                .into(),
                &declared::fixture("Attributes\\GroupDummy"),
                None,
                &php_array!["groups" => php_array!["name_converter"]],
            )
            .unwrap(),
    );
}

#[test]
fn testUnableToNormalizeObjectAttribute() {
    let (normalizer, _serializer) = normalizer();
    normalizer.set_serializer(Link::Strong(Arc::new(stubs::SerializerOnly)));

    let obj = declared::new(&local("GetSetDummy"), &[]);
    set(&obj, "setObject", std_class(PhpArray::new()));

    expect_error(
        normalizer.normalize(&Value::Object(obj), Some("any"), &PhpArray::new()),
        "LogicException",
        Some(
            "Cannot normalize attribute \"object\" because the injected serializer is not a normalizer",
        ),
    );
}

#[test]
fn testSiblingReference() {
    let (normalizer, _setup) = normalizer();
    // `new Serializer([$normalizer])` and `setSerializer()`: the helper
    // gives the normalizer the serializer.
    let _serializer = serializer(vec![normalizer.clone()]);

    let expected = php_array![
        "sibling0" => php_array!["coopTilleuls" => "Les-Tilleuls.coop"],
        "sibling1" => php_array!["coopTilleuls" => "Les-Tilleuls.coop"],
        "sibling2" => php_array!["coopTilleuls" => "Les-Tilleuls.coop"],
    ];
    assert_equals(
        expected,
        &norm(
            &normalizer,
            &declared::value(&declared::fixture("SiblingHolder"), &[]),
            None,
        ),
    );
}

#[test]
fn testDenormalizeNonExistingAttribute() {
    let (normalizer, _serializer) = normalizer();
    assert_equals(
        declared::value(&local("GetSetDummy"), &[]),
        &denorm(
            &normalizer,
            php_array!["non_existing" => true],
            &local("GetSetDummy"),
            None,
        ),
    );
}

#[test]
fn testDenormalizeShouldNotSetStaticAttribute() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["staticObject" => true],
        &local("GetSetDummy"),
        None,
    );

    assert_equals(declared::value(&local("GetSetDummy"), &[]), &obj);
    // `GetSetDummy::getStaticObject()`
    assert_eq!(
        Value::Null,
        crate::declared::bodies::get_set_dummy_static_object()
    );
}

#[test]
fn testNoTraversableSupport() {
    let (normalizer, _serializer) = normalizer();
    let array_object = Value::new_object(
        php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::new()),
    );
    assert!(!supports_normalization(&normalizer, &array_object));
}

#[test]
fn testNoStaticGetSetSupport() {
    let (normalizer, _serializer) = normalizer();
    assert!(!supports_normalization(
        &normalizer,
        &declared::value(&local("ObjectWithJustStaticSetterDummy"), &[]),
    ));
}

#[rstest]
#[case("Attributes\\ClassWithIgnoreAttribute")]
#[case("Attributes\\ClassWithIgnoreAnnotation")]
fn testNotIgnoredMethodSupport(#[case] class: &str) {
    let (normalizer, _serializer) = normalizer();
    assert!(!supports_normalization(
        &normalizer,
        &declared::value(&declared::fixture(class), &[]),
    ));
}

#[test]
fn testPrivateSetter() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foobar"],
        &local("ObjectWithPrivateSetterDummy"),
        None,
    );
    assert_equals("bar", &call(&obj, "getFoo"));
}

#[test]
fn testSetterCacheIgnoresCase() {
    let (normalizer, _serializer) = normalizer();
    for attribute in ["foo", "Foo", "FOO", "fOo"] {
        let obj = denorm(
            &normalizer,
            php_array![attribute => "bar"],
            &local("GetSetDummy"),
            None,
        );
        assert_eq!(Value::from("bar"), call(&obj, "getFoo"));
    }

    let wanted = format!("{}:setFoo", local("GetSetDummy"));
    let keys = setter_accessible_cache_keys()
        .into_iter()
        .filter(|key| key.eq_ignore_ascii_case(&wanted))
        .count();

    assert_eq!(1, keys);
}

#[test]
fn testHasGetterDenormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => true],
        &local("ObjectWithHasGetterDummy"),
        None,
    );
    assert_eq!(Value::Bool(true), call(&obj, "hasFoo"));
}

#[test]
fn testHasGetterNormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::new(&local("ObjectWithHasGetterDummy"), &[]);
    set(&obj, "setFoo", true);

    assert_equals(
        php_array!["foo" => true],
        &norm(&normalizer, &Value::Object(obj), Some("any")),
    );
}

#[test]
fn testCallMagicMethodDenormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["active" => true],
        &local("ObjectWithMagicMethod"),
        None,
    );
    assert_eq!(Value::Bool(true), call(&obj, "isActive"));
}

#[test]
fn testCallMagicMethodNormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::value(&local("ObjectWithMagicMethod"), &[]);

    assert_eq!(
        Value::from(php_array!["active" => true]),
        norm(&normalizer, &obj, Some("any")),
    );
}

#[test]
fn testUnrelatedErrorFromGetterIsNotSwallowed() {
    let normalizer = new_normalizer(GetSetMethodNormalizerArgs::default());

    expect_error(
        normalizer.normalize(
            &declared::value(&local("GetSetDummyWithThrowingGetter"), &[]),
            None,
            &php_array!["skip_uninitialized_values" => true],
        ),
        "\\TypeError",
        Some("intentional getter failure"),
    );
}

#[test]
fn testNormalizeWithDiscriminator() {
    let normalizer = discriminator_normalizer();

    assert_eq!(
        Value::from(php_array!["type" => "one", "url" => "URL_ONE"]),
        norm(
            &normalizer,
            &declared::value(&local("GetSetMethodDiscriminatedDummyOne"), &[]),
            None,
        ),
    );
}

#[test]
fn testNormalizeWithMethodNamesSimilarToAccessors() {
    let normalizer = new_normalizer(with_class_metadata_factory());

    let mut expected = php_array!["class" => "class"];
    expected.insert(Key::Int(123), Value::Int(123));
    assert_eq!(
        Value::from(expected),
        norm(
            &normalizer,
            &declared::value(&local("GetSetWithAccessorishMethod"), &[]),
            None,
        ),
    );
}

#[test]
fn testNormalizeWithScalarValueNormalizer() {
    let normalizer = new_normalizer(GetSetMethodNormalizerArgs::default());
    // `setSerializer(new Serializer([$normalizer, new ScalarNormalizer()]))`
    let _serializer = serializer(vec![normalizer.clone(), Arc::new(ScalarNormalizer)]);

    let obj = declared::new(&local("GetSetDummy"), &[]);
    set(&obj, "setFoo", "foo");
    set(&obj, "setBar", 10);
    set(&obj, "setBaz", true);
    set(&obj, "setCamelCase", "camelcase");

    assert_eq!(
        Value::from(php_array![
            "foo" => "FOO",
            "bar" => "10",
            "baz" => "1",
            "fooBar" => "FOO10",
            "camelCase" => "CAMELCASE",
            "object" => Value::Null,
        ]),
        norm(&normalizer, &Value::Object(obj), Some("any")),
    );
}

#[test]
fn testDenormalizeWithDiscriminator() {
    let normalizer = discriminator_normalizer();

    let denormalized = declared::new(&local("GetSetMethodDiscriminatedDummyTwo"), &[]);
    set(&denormalized, "setUrl", "url");

    assert_equals(
        Value::Object(denormalized),
        &denorm(
            &normalizer,
            php_array!["type" => "two", "url" => "url"],
            &local("GetSetMethodDummyInterface"),
            None,
        ),
    );
}

#[test]
fn testSupportsAndNormalizeDiscriminatedObjectWithoutAccessors() {
    let normalizer = discriminator_normalizer();
    let three = declared::value(&local("GetSetMethodDiscriminatedDummyThree"), &[]);

    assert!(supports_normalization(&normalizer, &three));
    assert_eq!(
        Value::from(php_array!["type" => "three"]),
        norm(&normalizer, &three, None),
    );
}

#[test]
fn testSupportsAndDenormalizeDiscriminatedObjectWithoutAccessors() {
    let normalizer = discriminator_normalizer();
    let class = local("GetSetMethodDiscriminatedDummyThree");

    assert!(supports_denormalization(
        &normalizer,
        &php_array!["type" => "three"].into(),
        &class,
    ));
    let obj = denorm(&normalizer, php_array!["type" => "three"], &class, None);
    assert!(obj.as_object().unwrap().instance_of(&class));
}

#[test]
fn testSupportsAndNormalizeWithOnlyParentGetter() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::new(&local("GetSetDummyChild"), &[]);
    set(&obj, "setFoo", "foo");
    let obj = Value::Object(obj);

    assert!(supports_normalization(&normalizer, &obj));
    assert_eq!(
        Value::from(php_array!["foo" => "foo"]),
        norm(&normalizer, &obj, None),
    );
}

#[test]
fn testSupportsAndDenormalizeWithOnlyParentSetter() {
    let (normalizer, _serializer) = normalizer();
    assert!(supports_denormalization(
        &normalizer,
        &php_array!["foo" => "foo"].into(),
        &local("GetSetDummyChild"),
    ));

    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo"],
        &local("GetSetDummyChild"),
        None,
    );
    assert_eq!(Value::from("foo"), call(&obj, "getFoo"));
}

#[rstest]
#[case(php_array!["foo" => "foo"], "getFoo", "foo")]
#[case(php_array!["bar" => "bar"], "getBar", "bar")]
fn testSupportsAndDenormalizeWithOptionalSetterArgument(
    #[case] data: PhpArray,
    #[case] method: &str,
    #[case] expected: &str,
) {
    let (normalizer, _serializer) = normalizer();
    let class = local("GetSetDummyWithOptionalAndMultipleSetterArgs");
    assert!(supports_denormalization(
        &normalizer,
        &data.clone().into(),
        &class,
    ));

    let obj = denorm(&normalizer, data, &class, None);
    assert_eq!(Value::from(expected), call(&obj, method));
}

#[test]
fn testSupportsAndDenormalizeConstructorOnlyObject() {
    let (normalizer, _serializer) = normalizer();
    let class = local("ImmutableDummy");
    assert!(supports_denormalization(
        &normalizer,
        &php_array!["x" => 1, "y" => 2].into(),
        &class,
    ));

    let obj = denorm(&normalizer, php_array!["x" => 1, "y" => 2], &class, None);
    assert_eq!(Value::Int(1), call(&obj, "getX"));
    assert_eq!(Value::Int(2), call(&obj, "getY"));
}

#[test]
fn testDoesNotSupportDenormalizationOfNonPublicConstructorOnlyObject() {
    let (normalizer, _serializer) = normalizer();
    assert!(!supports_denormalization(
        &normalizer,
        &php_array!["x" => 1].into(),
        &local("ImmutablePrivateConstructorDummy"),
    ));
}

#[test]
fn testDiscriminatorWithAllowExtraAttributesFalse() {
    // Discriminator type property should be allowed with allow_extra_attributes=false
    let normalizer = discriminator_normalizer();

    let obj = normalizer
        .denormalize(
            php_array!["type" => "one"].into(),
            &local("GetSetMethodDummyInterface"),
            None,
            &php_array!["allow_extra_attributes" => false],
        )
        .unwrap();

    assert!(
        obj.as_object()
            .unwrap()
            .instance_of(&local("GetSetMethodDiscriminatedDummyOne"))
    );
}

#[test]
fn testDenormalizeNestedDiscriminatorMapWithAllowExtraAttributesFalse() {
    let normalizer = discriminator_normalizer();

    let obj = normalizer
        .denormalize(
            php_array![
                "type" => "sub",
                "nested_type" => "sub_sub",
                "foo" => "FOO",
                "bar" => "BAR",
                "baz" => "BAZ",
            ]
            .into(),
            &local("GetSetMethodNestedDiscriminatorBase"),
            None,
            &php_array!["allow_extra_attributes" => false],
        )
        .unwrap();

    assert!(
        obj.as_object()
            .unwrap()
            .instance_of(&local("GetSetMethodNestedDiscriminatorSubSub"))
    );
    assert_eq!(Value::from("FOO"), call(&obj, "getFoo"));
    assert_eq!(Value::from("BAR"), call(&obj, "getBar"));
    assert_eq!(Value::from("BAZ"), call(&obj, "getBaz"));
}

#[test]
fn testSkipVoidNeverReturnTypeAccessors() {
    let (normalizer, _serializer) = normalizer();
    let data = norm(
        &normalizer,
        &declared::value(&declared::fixture("VoidNeverReturnTypeDummy"), &[]),
        None,
    );
    let data = data.as_array().unwrap();
    assert!(data.contains_key(&Key::from("normalProperty")));
    assert!(!data.contains_key(&Key::from("voidProperty")));
    assert!(!data.contains_key(&Key::from("neverProperty")));
    assert_equals("value", data.get(&Key::from("normalProperty")).unwrap());
}

#[test]
fn testNormalizeWithCanPrefixMethods() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::new(&local("GetSetDummyWithCanMethods"), &[]);
    set(&obj, "setName", "Alice");

    assert_equals(
        php_array!["name" => "Alice", "edit" => true, "delete" => false],
        &norm(&normalizer, &Value::Object(obj), Some("any")),
    );
}

#[test]
fn testNormalizeWithCanPrefixOnly() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::value(&local("GetSetDummyWithCanOnly"), &[]);

    assert!(supports_normalization(&normalizer, &obj));
    assert_equals(
        php_array!["read" => true, "write" => false],
        &norm(&normalizer, &obj, Some("any")),
    );
}
