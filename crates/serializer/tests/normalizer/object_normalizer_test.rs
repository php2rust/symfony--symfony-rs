//! ObjectNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/ObjectNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::mapping::factory::ClassMetadataFactory;
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::name_converter::MetadataAwareNameConverter;
use php2rs_rustfony_serializer::normalizer::{
    ArrayDenormalizer, DenormalizerInterface, NormalizerInterface, ObjectNormalizer,
    ObjectNormalizerArgs, SupportedTypes, SupportedTypesInterface,
};
use php2rs_rustfony_serializer::php::Callback;
use php2rs_rustfony_serializer::{Component, Context, Result, Serializer, SerializerComponent};
use rstest::rstest;
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};

use crate::declared::{self, assert_equals};
use crate::normalizer::features::{
    attributes, cacheable_object_attributes, callbacks, circular_reference, constructor_arguments,
    context_metadata, filter_bool, groups, ignored_attributes, max_depth, object_to_populate,
    skip_null_values, skip_uninitialized_values, type_enforcement,
};
use crate::normalizer::stubs;
use crate::normalizer::support::{self, component, serializer};

/// What the property info extractors return.
type TypeInfoResult<T> = std::result::Result<T, symfony_type_info::Exception>;

fn features(name: &str) -> String {
    declared::class(&format!("Normalizer\\Features\\{name}"))
}

/// `Tests/Fixtures/StdClassNormalizer.php`.
#[derive(Debug)]
pub struct StdClassNormalizer;

impl SupportedTypesInterface for StdClassNormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![("stdClass".to_owned(), Some(true))]
    }
}

impl NormalizerInterface for StdClassNormalizer {
    fn normalize(&self, _: &Value, _: Option<&str>, _: &Context) -> Result<Value> {
        Ok(Value::from("string_object"))
    }

    fn supports_normalization(&self, data: &Value, _: Option<&str>, _: &Context) -> Result<bool> {
        Ok(data.as_object().is_some_and(|o| o.class() == "stdClass"))
    }
}

impl SerializerComponent for StdClassNormalizer {
    fn debug_type(&self) -> String {
        declared::fixture("StdClassNormalizer")
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

/// `createNormalizer($defaultContext)`: the normalizer and the serializer
/// that holds it with `StdClassNormalizer` before it.
fn create_normalizer(args: ObjectNormalizerArgs) -> (Arc<ObjectNormalizer>, Arc<Serializer>) {
    declared::declare();
    let normalizer = Arc::new(ObjectNormalizer::new(args).unwrap());
    let component: Component = normalizer.clone();
    let serializer = Serializer::new(
        vec![Arc::new(StdClassNormalizer), component],
        vec![],
        PhpArray::new(),
    )
    .unwrap();
    (normalizer, serializer)
}

/// `setUp()`.
fn normalizer() -> (Arc<ObjectNormalizer>, Arc<Serializer>) {
    create_normalizer(ObjectNormalizerArgs::default())
}

fn new_object_dummy() -> php2rs_compatibility_tools::value::Object {
    declared::new(&features("ObjectDummy"), &[])
}

#[test]
fn testNormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = new_object_dummy();
    let object = StdClass::object(PhpArray::new());
    declared::call(&obj, "setFoo", &["foo".into()]);
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        &obj,
        "bar",
        "bar".into(),
    )
    .unwrap();
    declared::call(&obj, "setBaz", &[true.into()]);
    declared::call(&obj, "setCamelCase", &["camelcase".into()]);
    declared::call(&obj, "setObject", &[object]);
    declared::call(&obj, "setGo", &[true.into()]);

    assert_equals(
        php_array![
            "foo" => "foo",
            "bar" => "bar",
            "baz" => true,
            "fooBar" => "foobar",
            "camelCase" => "camelcase",
            "object" => "string_object",
            "go" => true,
        ],
        &normalizer
            .normalize(&Value::Object(obj), Some("any"), &PhpArray::new())
            .unwrap(),
    );
}

#[test]
fn testDenormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = normalizer
        .denormalize(
            php_array!["foo" => "foo", "bar" => "bar", "baz" => true, "fooBar" => "foobar"].into(),
            &features("ObjectDummy"),
            Some("any"),
            &PhpArray::new(),
        )
        .unwrap();
    let obj = obj.as_object().unwrap();
    assert_equals("foo", &declared::call(obj, "getFoo", &[]));
    assert_equals("bar", &declared::get(obj, "bar"));
    assert_eq!(Value::Bool(true), declared::call(obj, "isBaz", &[]));
}

// --- The feature traits' normalizers ---

fn class_metadata_factory() -> Arc<ClassMetadataFactory> {
    Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )))
}

fn object_normalizer(args: ObjectNormalizerArgs) -> Component {
    declared::declare();
    component(ObjectNormalizer::new(args).unwrap())
}

/// `$normalizer` with `new Serializer([$normalizer])` behind it.
fn with_serializer(normalizer: Component) -> Component {
    serializer(vec![normalizer.clone()]);
    normalizer
}

fn get_normalizer_for_attributes() -> Component {
    with_serializer(object_normalizer(ObjectNormalizerArgs::default()))
}

fn get_denormalizer_for_attributes() -> Component {
    with_serializer(object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
        ..ObjectNormalizerArgs::default()
    }))
}

fn get_normalizer_for_filter_bool() -> Component {
    object_normalizer(ObjectNormalizerArgs::default())
}

fn get_normalizer_for_callbacks() -> Component {
    object_normalizer(ObjectNormalizerArgs::default())
}

fn get_normalizer_for_callbacks_with_property_type_extractor() -> Component {
    object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(callbacks::get_callback_property_type_extractor()),
        ..ObjectNormalizerArgs::default()
    })
}

fn get_normalizer_for_circular_reference(default_context: PhpArray) -> Component {
    with_serializer(object_normalizer(ObjectNormalizerArgs {
        default_context,
        ..ObjectNormalizerArgs::default()
    }))
}

fn get_self_referencing_model() -> Value {
    declared::value(&declared::fixture("CircularReferenceDummy"), &[])
}

fn get_denormalizer_for_construct_arguments() -> Component {
    let factory = class_metadata_factory();
    with_serializer(object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(factory.clone()),
        name_converter: Some(Arc::new(MetadataAwareNameConverter::new(factory, None))),
        ..ObjectNormalizerArgs::default()
    }))
}

fn get_object_collection_with_expected_array() -> (Vec<Value>, Vec<PhpArray>) {
    let typed = features("TypedPropertiesObject");
    let with_getters = features("TypedPropertiesObjectWithGetters");
    let typed_props_object = declared::new(&typed, &[]);
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        &typed_props_object,
        "unInitialized",
        "value2".into(),
    )
    .unwrap();
    let second = declared::new(&with_getters, &[]);
    declared::call(&second, "setUninitialized", &["value2".into()]);
    (
        vec![
            declared::value(&typed, &[]),
            Value::Object(typed_props_object),
            declared::value(&with_getters, &[]),
            Value::Object(second),
        ],
        vec![
            php_array!["initialized" => "value", "initialized2" => "value"],
            php_array!["unInitialized" => "value2", "initialized" => "value", "initialized2" => "value"],
            php_array!["initialized" => "value", "initialized2" => "value"],
            php_array!["unInitialized" => "value2", "initialized" => "value", "initialized2" => "value"],
        ],
    )
}

fn get_normalizer_for_cacheable_object_attributes_test() -> Component {
    object_normalizer(ObjectNormalizerArgs::default())
}

fn get_denormalizer_for_type_enforcement() -> Component {
    let reflection = Arc::new(ReflectionExtractor::default());
    let extractor = Arc::new(PropertyInfoExtractor::new(
        vec![],
        vec![Arc::new(PhpDocExtractor::default()), reflection],
        vec![],
        vec![],
        vec![],
    ));
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(extractor),
        ..ObjectNormalizerArgs::default()
    });
    serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        normalizer.clone(),
    ]);
    normalizer
}

// --- AttributesTestTrait ---

#[test]
fn testAttributesNormalize() {
    attributes::test_attributes_normalize(&get_normalizer_for_attributes());
}

#[test]
fn testAttributesContextDenormalize() {
    attributes::test_attributes_context_denormalize(&get_denormalizer_for_attributes());
}

#[test]
fn testAttributesContextDenormalizeIgnoreExtraAttributes() {
    attributes::test_attributes_context_denormalize_ignore_extra_attributes(
        &get_denormalizer_for_attributes(),
    );
}

#[test]
fn testAttributesContextDenormalizeExceptionExtraAttributes() {
    attributes::test_attributes_context_denormalize_exception_extra_attributes(
        &get_denormalizer_for_attributes(),
    );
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

fn get_normalizer_for_groups() -> Component {
    with_serializer(object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    }))
}

fn get_denormalizer_for_groups() -> Component {
    object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    })
}

fn get_normalizer_for_ignored_attributes() -> Component {
    with_serializer(object_normalizer(ObjectNormalizerArgs::default()))
}

fn get_denormalizer_for_ignored_attributes() -> Component {
    with_serializer(object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
        ..ObjectNormalizerArgs::default()
    }))
}

fn get_normalizer_for_max_depth() -> Component {
    with_serializer(object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    }))
}

fn get_denormalizer_for_object_to_populate() -> Component {
    with_serializer(object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
        ..ObjectNormalizerArgs::default()
    }))
}

fn get_normalizer_for_skip_null_values() -> Component {
    object_normalizer(ObjectNormalizerArgs::default())
}

fn get_normalizer_for_skip_uninitialized_values() -> Component {
    object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    })
}

// --- ContextMetadataTestTrait ---

#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
fn testContextMetadataNormalize(#[case] case: usize) {
    context_metadata::test_context_metadata_normalize(
        &context_metadata::context_metadata_dummy_provider()[case],
    );
}

#[rstest]
#[case(0)]
#[case(1)]
#[case(2)]
fn testContextMetadataContextDenormalize(#[case] case: usize) {
    context_metadata::test_context_metadata_context_denormalize(
        &context_metadata::context_metadata_dummy_provider()[case],
    );
}

#[test]
fn testContextDenormalizeWithNameConverter() {
    context_metadata::test_context_denormalize_with_name_converter();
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

// --- SkipNullValuesTestTrait ---

#[test]
fn testSkipNullValues() {
    skip_null_values::test_skip_null_values(&get_normalizer_for_skip_null_values());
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
fn testRejectInvalidKey() {
    type_enforcement::test_reject_invalid_key(&get_denormalizer_for_type_enforcement());
}

#[test]
fn testDoNotRejectInvalidTypeOnDisableTypeEnforcementContextOption() {
    type_enforcement::test_do_not_reject_invalid_type_on_disable_type_enforcement_context_option(
        &get_denormalizer_for_type_enforcement(),
    );
}

// --- ObjectNormalizerTest's own tests ---

/// `Tests\Normalizer\$name::class`, a class the test file declares.
fn local(name: &str) -> String {
    declared::class(&format!("Normalizer\\{name}"))
}

fn write(object: &php2rs_compatibility_tools::value::Object, name: &str, value: impl Into<Value>) {
    php2rs_compatibility_tools::value::reflection::engine::write_property(
        object,
        name,
        value.into(),
    )
    .unwrap();
}

fn read(object: &Value, name: &str) -> Value {
    php2rs_compatibility_tools::value::reflection::engine::read_property(
        object.as_object().unwrap(),
        name,
    )
    .unwrap()
}

fn call(object: &Value, method: &str) -> Value {
    declared::call(object.as_object().unwrap(), method, &[])
}

fn norm(
    normalizer: &ObjectNormalizer,
    data: &Value,
    format: Option<&str>,
    context: &PhpArray,
) -> Value {
    normalizer.normalize(data, format, context).unwrap()
}

fn denorm(
    normalizer: &ObjectNormalizer,
    data: impl Into<Value>,
    ty: &str,
    format: Option<&str>,
    context: &PhpArray,
) -> php2rs_rustfony_serializer::Result<Value> {
    normalizer.denormalize(data.into(), ty, format, context)
}

#[test]
fn testNormalizeWithoutSerializer() {
    declared::declare();
    let obj = new_object_dummy();
    declared::call(&obj, "setFoo", &["foo".into()]);
    write(&obj, "bar", "bar");
    declared::call(&obj, "setBaz", &[true.into()]);
    declared::call(&obj, "setCamelCase", &["camelcase".into()]);
    declared::call(&obj, "setObject", &[Value::Null]);
    declared::call(&obj, "setGo", &[true.into()]);

    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap();
    assert_equals(
        php_array![
            "foo" => "foo",
            "bar" => "bar",
            "baz" => true,
            "fooBar" => "foobar",
            "camelCase" => "camelcase",
            "object" => Value::Null,
            "go" => true,
        ],
        &norm(
            &normalizer,
            &Value::Object(obj),
            Some("any"),
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeObjectWithUninitializedProperties() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::value(&declared::fixture("Php74Dummy"), &[]);
    assert_equals(
        php_array!["initializedProperty" => "defaultValue"],
        &norm(&normalizer, &obj, Some("any"), &PhpArray::new()),
    );
}

#[test]
fn testNormalizeObjectWithUnsetProperties() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::new(&local("ObjectInner"), &[]);
    obj.property_store().unwrap().unset("foo");
    assert_equals(
        php_array!["bar" => Value::Null],
        &norm(
            &normalizer,
            &Value::Object(obj),
            Some("any"),
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeObjectWithLazyProperties() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::new(&local("LazyObjectInner"), &[]);
    obj.property_store().unwrap().unset("foo");
    assert_equals(
        php_array!["foo" => 123, "bar" => Value::Null],
        &norm(
            &normalizer,
            &Value::Object(obj),
            Some("any"),
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeObjectWithUninitializedPrivateProperties() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::value(&declared::fixture("Php74DummyPrivate"), &[]);
    assert_equals(
        php_array!["initializedProperty" => "defaultValue"],
        &norm(&normalizer, &obj, Some("any"), &PhpArray::new()),
    );
}

#[test]
fn testNormalizeObjectWithPrivatePropertyWithoutGetter() {
    let (normalizer, _serializer) = normalizer();
    let obj = declared::value(&declared::fixture("DummyPrivatePropertyWithoutGetter"), &[]);
    assert_equals(
        php_array!["bar" => "bar"],
        &norm(&normalizer, &obj, Some("any"), &PhpArray::new()),
    );
}

#[test]
fn testDenormalizeEmptyXmlArray() {
    let normalizer = get_denormalizer_for_object_to_populate();
    let obj = crate::normalizer::support::denormalize(
        &normalizer,
        php_array!["bar" => ""],
        &features("ObjectDummy"),
        Some("xml"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(Value::Array(PhpArray::new()), read(&obj, "bar"));
}

#[test]
fn testDenormalizeWithObject() {
    let (normalizer, _serializer) = normalizer();
    let data = StdClass::object(php_array!["foo" => "foo", "bar" => "bar", "fooBar" => "foobar"]);
    let obj = denorm(
        &normalizer,
        data,
        &features("ObjectDummy"),
        Some("any"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &read(&obj, "bar"));
}

#[test]
fn testDenormalizeNull() {
    let (normalizer, _serializer) = normalizer();
    assert_equals(
        declared::value(&features("ObjectDummy"), &[]),
        &denorm(
            &normalizer,
            Value::Null,
            &features("ObjectDummy"),
            None,
            &PhpArray::new(),
        )
        .unwrap(),
    );
}

#[test]
fn testConstructorDenormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo", "bar" => "bar", "baz" => true, "fooBar" => "foobar"],
        &local("ObjectConstructorDummy"),
        Some("any"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &read(&obj, "bar"));
    assert_eq!(Value::Bool(true), call(&obj, "isBaz"));
}

#[test]
fn testConstructorDenormalizeWithNullArgument() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo", "bar" => Value::Null, "baz" => true],
        &local("ObjectConstructorDummy"),
        Some("any"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_eq!(Value::Null, read(&obj, "bar"));
    assert_eq!(Value::Bool(true), call(&obj, "isBaz"));
}

#[test]
fn testConstructorDenormalizeWithMissingOptionalArgument() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "test", "baz" => php_array![1, 2, 3]],
        &local("ObjectConstructorOptionalArgsDummy"),
        Some("any"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_equals("test", &call(&obj, "getFoo"));
    assert_equals(PhpArray::new(), &read(&obj, "bar"));
    assert_equals(php_array![1, 2, 3], &call(&obj, "getBaz"));
}

#[test]
fn testConstructorDenormalizeWithOptionalDefaultArgument() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["bar" => "test"],
        &local("ObjectConstructorArgsWithDefaultValueDummy"),
        Some("any"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_equals(PhpArray::new(), &call(&obj, "getFoo"));
    assert_equals("test", &call(&obj, "getBar"));
}

#[test]
fn testConstructorWithObjectDenormalize() {
    let (normalizer, _serializer) = normalizer();
    let data = StdClass::object(
        php_array!["foo" => "foo", "bar" => "bar", "baz" => true, "fooBar" => "foobar"],
    );
    let obj = denorm(
        &normalizer,
        data,
        &local("ObjectConstructorDummy"),
        Some("any"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &read(&obj, "bar"));
}

#[test]
fn testConstructorWithObjectDenormalizeUsingPropertyInfoExtractor() {
    declared::declare();
    // `$this->createStub(ObjectSerializerNormalizer::class)`: a serializer
    // that answers null.
    let normalizer = Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            property_info_extractor: Some(Arc::new(PropertyInfoExtractor::new(
                vec![],
                vec![],
                vec![],
                vec![],
                vec![],
            ))),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    );
    let stub: Component = Arc::new(stubs::NullSerializer);
    php2rs_rustfony_serializer::SerializerAwareInterface::set_serializer(
        &*normalizer,
        php2rs_rustfony_serializer::Link::Strong(stub),
    );
    let data = StdClass::object(
        php_array!["foo" => "foo", "bar" => "bar", "baz" => true, "fooBar" => "foobar"],
    );
    let obj = denorm(
        &normalizer,
        data,
        &local("ObjectConstructorDummy"),
        Some("any"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &read(&obj, "bar"));
}

/// The anonymous `PropertyInfoExtractorInterface` of
/// testConstructorParameterTypeIsUsedWhenPropertyTypeExtractorReturnsDifferentType.
#[derive(Debug)]
struct ConversionExtractor;

fn is_conversion_attributes(class: &str, property: &str) -> bool {
    class == local("SerializerConstructorTypeConversionDummy") && property == "attributes"
}

impl symfony_property_info::PropertyTypeExtractor for ConversionExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        _: &symfony_property_info::Context,
    ) -> std::result::Result<Option<symfony_type_info::Type>, symfony_type_info::Exception> {
        if is_conversion_attributes(class, property) {
            return Ok(Some(symfony_type_info::Type::list(Some(
                symfony_type_info::Type::string(),
            ))?));
        }
        Ok(None)
    }
}

impl symfony_property_info::PropertyDescriptionExtractor for ConversionExtractor {
    fn get_short_description(
        &self,
        _: &str,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> Option<String> {
        None
    }

    fn get_long_description(
        &self,
        _: &str,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> Option<String> {
        None
    }
}

impl symfony_property_info::PropertyAccessExtractor for ConversionExtractor {
    fn is_readable(
        &self,
        _: &str,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> TypeInfoResult<Option<bool>> {
        Ok(None)
    }

    fn is_writable(
        &self,
        class: &str,
        property: &str,
        _: &symfony_property_info::Context,
    ) -> TypeInfoResult<Option<bool>> {
        Ok(Some(!is_conversion_attributes(class, property)))
    }
}

impl php2rs_rustfony_serializer::normalizer::object_normalizer::ObjectInfoExtractor
    for ConversionExtractor
{
}

impl symfony_property_info::PropertyListExtractor for ConversionExtractor {
    fn get_properties(
        &self,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> TypeInfoResult<Option<Vec<String>>> {
        Ok(None)
    }
}

#[test]
fn testConstructorParameterTypeIsUsedWhenPropertyTypeExtractorReturnsDifferentType() {
    declared::declare();
    let extractor = Arc::new(ConversionExtractor);
    let normalizer = component(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            property_type_extractor: Some(extractor.clone()),
            property_info_extractor: Some(extractor),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    );
    serializer(vec![normalizer.clone()]);
    let obj = crate::normalizer::support::denormalize(
        &normalizer,
        php_array!["attributes" => "displayName,userName"],
        &local("SerializerConstructorTypeConversionDummy"),
        Some("csv"),
        &php_array!["collect_denormalization_errors" => true],
    )
    .unwrap();
    assert_eq!(
        local("SerializerConstructorTypeConversionDummy"),
        obj.as_object().unwrap().class()
    );
    let object = obj.as_object().unwrap();
    assert_eq!(
        Value::Bool(false),
        declared::call(object, "isAttributeAllowed", &["displayName".into()])
    );
    assert_eq!(
        Value::Bool(false),
        declared::call(object, "isAttributeAllowed", &["userName".into()])
    );
}

/// The anonymous `PropertyTypeExtractorInterface` of
/// testCollectionPropertyTypeNotOverriddenByNullableConstructorParameterType.
#[derive(Debug)]
struct NullableArrayExtractor;

impl symfony_property_info::PropertyTypeExtractor for NullableArrayExtractor {
    fn get_type(
        &self,
        class: &str,
        property: &str,
        _: &symfony_property_info::Context,
    ) -> std::result::Result<Option<symfony_type_info::Type>, symfony_type_info::Exception> {
        if class == local("NullableArrayWithObjectsDummy") && property == "items" {
            return Ok(Some(symfony_type_info::Type::array(
                Some(symfony_type_info::Type::object_of(&local(
                    "NullableArrayItemDummy",
                ))),
                None,
                symfony_type_info::IsList::No,
            )?));
        }
        Ok(None)
    }
}

#[test]
fn testCollectionPropertyTypeNotOverriddenByNullableConstructorParameterType() {
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(Arc::new(NullableArrayExtractor)),
        ..ObjectNormalizerArgs::default()
    });
    serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        normalizer.clone(),
    ]);
    let obj = crate::normalizer::support::denormalize(
        &normalizer,
        php_array!["items" => php_array![php_array!["name" => "foo"]]],
        &local("NullableArrayWithObjectsDummy"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(
        local("NullableArrayWithObjectsDummy"),
        obj.as_object().unwrap().class()
    );
    let items = read(&obj, "items");
    let items = items.as_array().unwrap();
    assert_eq!(1, items.len());
    let item = items.get(&0.into()).unwrap();
    assert_eq!(
        local("NullableArrayItemDummy"),
        item.as_object().unwrap().class()
    );
    assert_eq!(Value::from("foo"), read(item, "name"));
}

fn plain_with_serializer() -> Component {
    with_serializer(object_normalizer(ObjectNormalizerArgs::default()))
}

#[test]
fn testConstructorWithObjectTypeHintDenormalize() {
    let normalizer = plain_with_serializer();
    let data = php_array!["id" => 10, "inner" => php_array!["foo" => "oof", "bar" => "rab"]];
    let obj = crate::normalizer::support::denormalize(
        &normalizer,
        data,
        &local("DummyWithConstructorObject"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(
        local("DummyWithConstructorObject"),
        obj.as_object().unwrap().class()
    );
    assert_equals(10, &call(&obj, "getId"));
    let inner = call(&obj, "getInner");
    assert_eq!(local("ObjectInner"), inner.as_object().unwrap().class());
    assert_equals("oof", &read(&inner, "foo"));
    assert_equals("rab", &read(&inner, "bar"));
}

#[test]
fn testConstructorWithUnconstructableNullableObjectTypeHintDenormalize() {
    let normalizer = plain_with_serializer();
    let obj = crate::normalizer::support::denormalize(
        &normalizer,
        php_array!["id" => 10, "inner" => Value::Null],
        &local("DummyWithNullableConstructorObject"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(
        local("DummyWithNullableConstructorObject"),
        obj.as_object().unwrap().class()
    );
    assert_equals(10, &call(&obj, "getId"));
    assert_eq!(Value::Null, call(&obj, "getInner"));
}

#[test]
fn testConstructorWithUnknownObjectTypeHintDenormalize() {
    let normalizer = plain_with_serializer();
    crate::normalizer::support::expect_error(
        crate::normalizer::support::denormalize(
            &normalizer,
            php_array!["id" => 10, "unknown" => php_array!["foo" => "oof", "bar" => "rab"]],
            &local("DummyWithConstructorInexistingObject"),
            None,
            &PhpArray::new(),
        ),
        "RuntimeException",
        Some("Could not determine the class of the parameter \"unknown\"."),
    );
}

#[test]
fn testConstructorWithNotMatchingUnionTypes() {
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        property_type_extractor: Some(Arc::new(PropertyInfoExtractor::new(
            vec![],
            vec![Arc::new(ReflectionExtractor::default())],
            vec![],
            vec![],
            vec![],
        ))),
        ..ObjectNormalizerArgs::default()
    });
    crate::normalizer::support::expect_error(
        crate::normalizer::support::denormalize(
            &normalizer,
            php_array!["value" => "string", "value2" => "string"],
            &declared::fixture("DummyWithUnion"),
            Some("xml"),
            &php_array!["allow_extra_attributes" => false],
        ),
        "NotNormalizableValueException",
        Some(
            "The type of the \"value\" attribute for class \"Symfony\\Component\\Serializer\\Tests\\Fixtures\\DummyWithUnion\" must be one of \"float\", \"int\" (\"string\" given).",
        ),
    );
}

#[test]
fn testTypeMismatchOnTypedPropertyIsCollectedAsDenormalizationError() {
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
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(extractor),
        ..ObjectNormalizerArgs::default()
    });
    let serializer = serializer(vec![normalizer]);
    let error = serializer
        .denormalize(
            php_array!["name" => php_array!["oops"]].into(),
            &local("ObjectTypedDummy"),
            None,
            &php_array!["collect_denormalization_errors" => true, "disable_type_enforcement" => true],
        )
        .expect_err("Expected a \"PartialDenormalizationException\".");
    let partial = error.partial().expect("a PartialDenormalizationException");
    assert_eq!(1, partial.not_normalizable_errors.len());
    let error = &partial.not_normalizable_errors[0];
    let php2rs_rustfony_serializer::exception::Class::NotNormalizableValue(details) = &error.class
    else {
        panic!("a NotNormalizableValueException: {error:?}");
    };
    assert_eq!(Some("name"), details.path.as_deref());
    assert_eq!(Some("array"), details.current_type.as_deref());
    // `class_exists(InvalidTypeException::class)`: the port has it.
    assert_eq!(Some(vec!["string".to_owned()]), details.expected_types);
}

#[test]
fn testAttributesContextDenormalizeConstructor() {
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
        ..ObjectNormalizerArgs::default()
    });
    let serializer = serializer(vec![normalizer]);
    let object_inner = declared::new(&local("ObjectInner"), &[]);
    write(&object_inner, "bar", "bar");
    let obj = declared::value(
        &local("DummyWithConstructorObjectAndDefaultValue"),
        &["a".into(), Value::Object(object_inner)],
    );
    assert_equals(
        obj,
        &serializer
            .denormalize(
                php_array!["foo" => "b", "inner" => php_array!["foo" => "foo", "bar" => "bar"]]
                    .into(),
                &local("DummyWithConstructorObjectAndDefaultValue"),
                None,
                &php_array!["attributes" => php_array!["inner" => php_array!["bar"]]],
            )
            .unwrap(),
    );
}

#[test]
fn testNormalizeSameObjectWithDifferentAttributes() {
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    });
    serializer(vec![normalizer.clone()]);
    let dummy = declared::new(&local("ObjectOuter"), &[]);
    let foo = declared::new(&local("ObjectInner"), &[]);
    write(&foo, "foo", "foo.foo");
    write(&foo, "bar", "foo.bar");
    write(&dummy, "foo", Value::Object(foo));
    let bar = declared::new(&local("ObjectInner"), &[]);
    write(&bar, "foo", "bar.foo");
    write(&bar, "bar", "bar.bar");
    write(&dummy, "bar", Value::Object(bar));
    assert_equals(
        php_array![
            "foo" => php_array!["bar" => "foo.bar"],
            "bar" => php_array!["foo" => "bar.foo"],
        ],
        &crate::normalizer::support::normalize(
            &normalizer,
            &Value::Object(dummy),
            Some("json"),
            &php_array!["attributes" => php_array!["foo" => php_array!["bar"], "bar" => php_array!["foo"]]],
        )
        .unwrap(),
    );
}

#[test]
fn testSiblingReference() {
    let (normalizer, _serializer) = normalizer();
    let sibling_holder = declared::value(&declared::fixture("SiblingHolder"), &[]);
    let expected = php_array![
        "sibling0" => php_array!["coopTilleuls" => "Les-Tilleuls.coop"],
        "sibling1" => php_array!["coopTilleuls" => "Les-Tilleuls.coop"],
        "sibling2" => php_array!["coopTilleuls" => "Les-Tilleuls.coop"],
    ];
    assert_equals(
        expected,
        &norm(&normalizer, &sibling_holder, None, &PhpArray::new()),
    );
}

fn with_name_converter(
    name_converter: Arc<dyn php2rs_rustfony_serializer::name_converter::NameConverterInterface>,
    factory: Arc<ClassMetadataFactory>,
) -> (Arc<ObjectNormalizer>, Arc<Serializer>) {
    create_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(factory),
        name_converter: Some(name_converter),
        ..ObjectNormalizerArgs::default()
    })
}

#[test]
fn testGroupsNormalizeWithNameConverter() {
    let (normalizer, _serializer) = with_name_converter(
        Arc::new(
            php2rs_rustfony_serializer::name_converter::CamelCaseToSnakeCaseNameConverter::new(
                None, true,
            ),
        ),
        class_metadata_factory(),
    );
    let obj = declared::new(&declared::fixture("Attributes\\GroupDummy"), &[]);
    declared::call(&obj, "setFooBar", &["@dunglas".into()]);
    declared::call(&obj, "setSymfony", &["@coopTilleuls".into()]);
    declared::call(&obj, "setCoopTilleuls", &["les-tilleuls.coop".into()]);
    assert_equals(
        php_array!["bar" => Value::Null, "foo_bar" => "@dunglas", "symfony" => "@coopTilleuls"],
        &norm(
            &normalizer,
            &Value::Object(obj),
            None,
            &php_array!["groups" => php_array!["name_converter"]],
        ),
    );
}

#[test]
fn testGroupsDenormalizeWithNameConverter() {
    let (normalizer, _serializer) = with_name_converter(
        Arc::new(
            php2rs_rustfony_serializer::name_converter::CamelCaseToSnakeCaseNameConverter::new(
                None, true,
            ),
        ),
        class_metadata_factory(),
    );
    let obj = declared::new(&declared::fixture("Attributes\\GroupDummy"), &[]);
    declared::call(&obj, "setFooBar", &["@dunglas".into()]);
    declared::call(&obj, "setSymfony", &["@coopTilleuls".into()]);
    assert_equals(
        Value::Object(obj),
        &denorm(
            &normalizer,
            php_array![
                "bar" => Value::Null,
                "foo_bar" => "@dunglas",
                "symfony" => "@coopTilleuls",
                "coop_tilleuls" => "les-tilleuls.coop",
            ],
            &declared::fixture("Attributes\\GroupDummy"),
            None,
            &php_array!["groups" => php_array!["name_converter"]],
        )
        .unwrap(),
    );
}

#[test]
fn testGroupsDenormalizeWithMetaDataNameConverter() {
    let factory = class_metadata_factory();
    let (normalizer, _serializer) = with_name_converter(
        Arc::new(MetadataAwareNameConverter::new(factory.clone(), None)),
        factory,
    );
    let obj = declared::new(&declared::fixture("OtherSerializedNameDummy"), &[]);
    declared::call(&obj, "setBuz", &["Aldrin".into()]);
    assert_equals(
        Value::Object(obj),
        &denorm(
            &normalizer,
            php_array!["buz" => "Aldrin"],
            "Symfony\\Component\\Serializer\\Tests\\Fixtures\\OtherSerializedNameDummy",
            None,
            &php_array!["groups" => php_array!["a"]],
        )
        .unwrap(),
    );
}

#[test]
fn testDenormalizeSerializedNameOfGroupedAttributeWithoutContextGroups() {
    let factory = class_metadata_factory();
    let (normalizer, _serializer) = with_name_converter(
        Arc::new(MetadataAwareNameConverter::new(factory.clone(), None)),
        factory,
    );
    let obj = declared::new(&declared::fixture("OtherSerializedNameDummy"), &[]);
    write(&obj, "qux", "Aldrin");
    assert_equals(
        Value::Object(obj),
        &denorm(
            &normalizer,
            php_array!["quux" => "Aldrin"],
            &declared::fixture("OtherSerializedNameDummy"),
            None,
            &PhpArray::new(),
        )
        .unwrap(),
    );
}

#[test]
fn testUnableToNormalizeObjectAttribute() {
    use php2rs_rustfony_serializer::{Link, SerializerAwareInterface};
    let (normalizer, _serializer) = normalizer();
    normalizer.set_serializer(Link::Strong(Arc::new(stubs::SerializerOnly)));
    let obj = new_object_dummy();
    declared::call(&obj, "setObject", &[StdClass::object(PhpArray::new())]);
    crate::normalizer::support::expect_error(
        normalizer.normalize(&Value::Object(obj), Some("any"), &PhpArray::new()),
        "LogicException",
        Some(
            "Cannot normalize attribute \"object\" because the injected serializer is not a normalizer",
        ),
    );
}

#[test]
fn testDenormalizeNonExistingAttribute() {
    let (normalizer, _serializer) = normalizer();
    assert_equals(
        Value::Object(new_object_dummy()),
        &denorm(
            &normalizer,
            php_array!["non_existing" => true],
            &features("ObjectDummy"),
            None,
            &PhpArray::new(),
        )
        .unwrap(),
    );
}

#[test]
fn testDenormalizeMagicSet() {
    let (normalizer, _serializer) = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["param1" => "test", "param2" => 42],
        &declared::fixture("MagicSetDummy"),
        Some("any"),
        &php_array!["allow_extra_attributes" => true],
    )
    .unwrap();
    let params = read(&obj, "params");
    let params = params.as_array().unwrap();
    assert_eq!(
        Some(&Value::from("test")),
        params.get(&php2rs_compatibility_tools::value::array::Key::from(
            "param1"
        ))
    );
    assert_eq!(
        Some(&Value::from(42)),
        params.get(&php2rs_compatibility_tools::value::array::Key::from(
            "param2"
        ))
    );
}

type CachedInfo = symfony_property_info::PropertyInfoCacheExtractor<
    PropertyInfoExtractor,
    symfony_cache::ArrayAdapter,
>;

/// `new PropertyInfoCacheExtractor(new PropertyInfoExtractor([], [new
/// ReflectionExtractor()], [], [new ReflectionExtractor()]), $cache)`
/// and the `ObjectNormalizer` that uses it as type and access extractor.
fn cached_property_info() -> (symfony_cache::ArrayAdapter, ObjectNormalizer) {
    declared::declare();
    let cache = symfony_cache::ArrayAdapter::default();
    let property_info: Arc<CachedInfo> =
        Arc::new(symfony_property_info::PropertyInfoCacheExtractor::new(
            PropertyInfoExtractor::new(
                vec![],
                vec![Arc::new(ReflectionExtractor::default())],
                vec![],
                vec![Arc::new(ReflectionExtractor::default())],
                vec![],
            ),
            cache.clone(),
        ));
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_type_extractor: Some(property_info.clone()),
        property_info_extractor: Some(property_info),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    (cache, normalizer)
}

/// `$cache->getValues()`, comparable.
fn cache_values(cache: &symfony_cache::ArrayAdapter) -> Vec<String> {
    cache
        .get_values(false)
        .iter()
        .map(|(key, value)| format!("{}={value:?}", String::from_utf8_lossy(key)))
        .collect()
}

#[test]
fn testDenormalizeDoesNotLookUpUnknownAttributes() {
    let (cache, normalizer) = cached_property_info();
    denorm(
        &normalizer,
        php_array!["foo" => "foo"],
        &features("ObjectDummy"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    let cached_values = cache_values(&cache);

    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo", "foo_" => "bar", "unknown1" => 1, "unknown2" => 2],
        &features("ObjectDummy"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    assert_equals("bar", &call(&obj, "getFoo"));
    assert_eq!(cached_values, cache_values(&cache));
}

/// `new class { public $foo; public $values = []; public function
/// __set(string $name, $value): void { $this->values[$name] = $value; } }`
fn magic_set_object() -> php2rs_compatibility_tools::value::Object {
    use php2rs_compatibility_tools::value::reflection::{ClassInfo, Visibility};
    let name = declared::anonymous(
        "/work/upstream/symfony/serializer/Tests/Normalizer/ObjectNormalizerTest.php",
        981,
    );
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let info = ClassInfo::new(&name)
            .property(declared_property_default(&name, "foo", Value::Null))
            .property(declared_property_default(
                &name,
                "values",
                Value::Array(PhpArray::new()),
            ))
            .method(declared::signature(
                &name,
                "__set(string name, value): void",
            ));
        let _ = Visibility::Public;
        declared::define(
            info,
            &[("__set", |this, args| {
                let mut values = this.get("values")?.as_array().cloned().unwrap_or_default();
                values.insert(
                    php2rs_compatibility_tools::value::array::Key::from_value(&args[0])
                        .expect("a key"),
                    args[1].clone(),
                );
                this.set("values", Value::Array(values))?;
                Ok(Value::Null)
            })],
            php2rs_rustfony_serializer::php::attribute::ClassAttributes::default(),
        );
    }
    declared::new(&name, &[])
}

fn declared_property_default(
    class: &str,
    name: &str,
    default: Value,
) -> php2rs_compatibility_tools::value::reflection::PropertyInfo {
    declared::declared_property(
        class,
        name,
        php2rs_compatibility_tools::value::reflection::Visibility::Public,
        None,
    )
    .default_value(default)
}

#[test]
fn testDenormalizeDoesNotLookUpMagicAttributes() {
    let object = magic_set_object();
    let class = object.class().to_owned();
    let (cache, normalizer) = cached_property_info();
    let context = php_array!["object_to_populate" => Value::Object(object.clone())];
    denorm(
        &normalizer,
        php_array!["foo" => "foo"],
        &class,
        None,
        &context,
    )
    .unwrap();
    let cached_values = cache_values(&cache);

    denorm(
        &normalizer,
        php_array!["foo" => "foo", "bar" => "bar", "baz" => "baz"],
        &class,
        None,
        &context,
    )
    .unwrap();
    assert_eq!(
        Value::Array(php_array!["bar" => "bar", "baz" => "baz"]),
        declared::get(&object, "values")
    );
    assert_eq!(cached_values, cache_values(&cache));
}

#[test]
fn testDenormalizeLooksUpCaseVariantsByTheirDeclaredName() {
    let (cache, normalizer) = cached_property_info();
    let serializer = serializer(vec![component(normalizer)]);
    serializer
        .denormalize(
            php_array!["inner" => php_array!["foo" => "foo"]].into(),
            &local("ObjectOuter"),
            None,
            &PhpArray::new(),
        )
        .unwrap();
    let cached_values = cache_values(&cache);

    for attribute in ["INNER", "Inner", "iNnEr"] {
        let mut data = PhpArray::new();
        data.insert(attribute, php_array!["foo" => "foo"].into());
        let obj = serializer
            .denormalize(data.into(), &local("ObjectOuter"), None, &PhpArray::new())
            .unwrap();
        let inner = call(&obj, "getInner");
        assert_eq!(local("ObjectInner"), inner.as_object().unwrap().class());
        assert_eq!(Value::from("foo"), read(&inner, "foo"));
    }
    assert_eq!(cached_values, cache_values(&cache));
}

#[test]
fn testNoTraversableSupport() {
    let (normalizer, _serializer) = normalizer();
    let array_object = Value::new_object(
        php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::new()),
    );
    assert!(
        !normalizer
            .supports_normalization(&array_object, None, &PhpArray::new())
            .unwrap()
    );
}

#[test]
fn testNormalizeStatic() {
    let (normalizer, _serializer) = normalizer();
    assert_equals(
        php_array!["foo" => "K"],
        &norm(
            &normalizer,
            &declared::value(&local("ObjectWithStaticPropertiesAndMethods"), &[]),
            None,
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeStaticWithGroups() {
    let (normalizer, _serializer) = create_normalizer(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    });
    assert_equals(
        php_array!["baz" => "L"],
        &norm(
            &normalizer,
            &declared::value(&local("ObjectWithStaticMethodWithGroups"), &[]),
            None,
            &php_array!["groups" => php_array!["test"]],
        ),
    );
}

#[test]
fn testNormalizeUpperCaseAttributes() {
    let (normalizer, _serializer) = normalizer();
    assert_equals(
        php_array!["Foo" => "Foo", "Bar" => "BarBar"],
        &norm(
            &normalizer,
            &declared::value(&local("ObjectWithUpperCaseAttributeNames"), &[]),
            None,
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeNotSerializableContext() {
    let (normalizer, _serializer) = normalizer();
    let expected = php_array![
        "foo" => Value::Null,
        "baz" => Value::Null,
        "fooBar" => "",
        "camelCase" => Value::Null,
        "object" => Value::Null,
        "bar" => Value::Null,
        "go" => Value::Null,
    ];
    let context = php_array!["not_serializable" => php2rs_rustfony_serializer::php::Callback::object(|_| Ok(Value::Null))];
    assert_equals(
        expected,
        &norm(
            &normalizer,
            &Value::Object(new_object_dummy()),
            None,
            &context,
        ),
    );
}

#[test]
fn testIsWritableCacheSizeLimit() {
    let (normalizer, _serializer) = normalizer();
    for i in 0..2000 {
        let mut data = PhpArray::new();
        data.insert(format!("unknown{i}"), "value".into());
        denorm(
            &normalizer,
            data,
            &features("ObjectDummy"),
            None,
            &PhpArray::new(),
        )
        .unwrap();
    }
    assert!(normalizer.is_writable_cache_len() <= 1001);
}

#[test]
fn testThrowUnexpectedValueException() {
    let (normalizer, _serializer) = normalizer();
    crate::normalizer::support::expect_error(
        denorm(
            &normalizer,
            php_array!["foo" => "bar"],
            &local("ObjectTypeHinted"),
            None,
            &PhpArray::new(),
        ),
        "UnexpectedValueException",
        None,
    );
}

/// `new Serializer([new ArrayDenormalizer(), new DateTimeNormalizer(),
/// new ObjectNormalizer(null, null, null, new PropertyInfoExtractor([],
/// [new PhpDocExtractor(), new ReflectionExtractor()]))])`.
fn php_doc_serializer() -> Arc<Serializer> {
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
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(extractor),
        ..ObjectNormalizerArgs::default()
    });
    serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        Arc::new(php2rs_rustfony_serializer::normalizer::DateTimeNormalizer::new(&PhpArray::new())),
        normalizer,
    ])
}

#[test]
fn testDenomalizeRecursive() {
    let serializer = php_doc_serializer();
    let obj = serializer
        .denormalize(
            php_array![
                "inner" => php_array!["foo" => "foo", "bar" => "bar"],
                "date" => "1988/01/21",
                "inners" => php_array![php_array!["foo" => 1], php_array!["foo" => 2]],
            ]
            .into(),
            &local("ObjectOuter"),
            None,
            &php_array!["datetime_format" => "Y/m/d"],
        )
        .unwrap();
    let inner = call(&obj, "getInner");
    assert_eq!(Value::from("foo"), read(&inner, "foo"));
    assert_eq!(Value::from("bar"), read(&inner, "bar"));
    let date = call(&obj, "getDate");
    let date = date
        .as_object()
        .unwrap()
        .call_method("format", &["Y-m-d".into()])
        .unwrap()
        .unwrap();
    assert_eq!(Value::from("1988-01-21"), date);
    let inners = call(&obj, "getInners");
    let inners = inners.as_array().unwrap();
    assert_eq!(Value::from(1), read(inners.get(&0.into()).unwrap(), "foo"));
    assert_eq!(Value::from(2), read(inners.get(&1.into()).unwrap(), "foo"));
}

#[test]
fn testAcceptJsonNumber() {
    let serializer = php_doc_serializer();
    for format in ["json", "jsonld"] {
        let obj = serializer
            .denormalize(
                php_array!["number" => 10].into(),
                &local("JsonNumber"),
                Some(format),
                &PhpArray::new(),
            )
            .unwrap();
        assert_eq!(Value::Float(10.0), read(&obj, "number"));
    }
}

#[test]
fn testJsonIntegerStaysIntWhenUnionAcceptsInt() {
    let serializer = php_doc_serializer();
    let denormalize = |data: PhpArray| {
        serializer
            .denormalize(
                data.into(),
                &local("JsonIntOrFloat"),
                Some("json"),
                &PhpArray::new(),
            )
            .unwrap()
    };
    assert_eq!(
        Value::from(50),
        read(&denormalize(php_array!["number" => 50]), "number")
    );
    assert_eq!(
        Value::from(50),
        read(
            &denormalize(php_array!["nullableNumber" => 50]),
            "nullableNumber"
        )
    );
    assert_eq!(
        Value::Float(1.5),
        read(&denormalize(php_array!["number" => 1.5]), "number")
    );
}

#[test]
fn testExtractAttributesRespectsContext() {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap();
    let data = new_object_dummy();
    declared::call(&data, "setFoo", &["bar".into()]);
    write(&data, "bar", "foo");
    assert_eq!(
        Value::Array(php_array!["foo" => "bar", "bar" => "foo"]),
        norm(
            &normalizer,
            &Value::Object(data),
            None,
            &php_array!["attributes" => php_array!["foo", "bar"]]
        ),
    );
}

#[test]
fn testDenormalizeFalsePseudoType() {
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(Arc::new(PropertyInfoExtractor::new(
            vec![],
            vec![Arc::new(ReflectionExtractor::default())],
            vec![],
            vec![],
            vec![],
        ))),
        ..ObjectNormalizerArgs::default()
    });
    let serializer = serializer(vec![normalizer]);
    let object = serializer
        .denormalize(
            php_array!["canBeFalseOrString" => false].into(),
            &declared::fixture("Php80Dummy"),
            None,
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(Value::Bool(false), read(&object, "canBeFalseOrString"));
}

/// The anonymous `NameConverterInterface` of testNameConverterProperties.
#[derive(Debug)]
struct FormatNameConverter;

impl php2rs_rustfony_serializer::name_converter::NameConverterInterface for FormatNameConverter {
    fn normalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        let context_foo = context
            .get(&php2rs_compatibility_tools::value::array::Key::from("foo"))
            .map(|v| {
                v.to_php_string()
                    .map_or_default(|s| s.to_string_lossy().into_owned())
            });
        Ok(format!(
            "{property_name}-{}-{}-{}",
            class.unwrap_or_default(),
            format.unwrap_or_default(),
            context_foo.unwrap_or_default()
        ))
    }

    fn denormalize(
        &self,
        property_name: &str,
        class: Option<&str>,
        format: Option<&str>,
        context: &Context,
    ) -> Result<String> {
        self.normalize(property_name, class, format, context)
    }
}

#[test]
fn testNameConverterProperties() {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        name_converter: Some(Arc::new(FormatNameConverter)),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let result = norm(
        &normalizer,
        &Value::Object(new_object_dummy()),
        Some("json"),
        &php_array!["foo" => "bar"],
    );
    assert!(result.as_array().unwrap().contains_key(
        &php2rs_compatibility_tools::value::array::Key::from(
            "foo-Symfony\\Component\\Serializer\\Tests\\Normalizer\\Features\\ObjectDummy-json-bar"
        )
    ));
}

fn filled_object_dummy(class: &str) -> php2rs_compatibility_tools::value::Object {
    let obj = declared::new(class, &[]);
    declared::call(&obj, "setFoo", &["foo".into()]);
    write(&obj, "bar", "bar");
    declared::call(&obj, "setBaz", &[true.into()]);
    declared::call(&obj, "setCamelCase", &["camelcase".into()]);
    write(&obj, "unwantedProperty", "notwanted");
    obj
}

#[test]
fn testDefaultObjectClassResolver() {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap();
    let obj = filled_object_dummy(&features("ObjectDummy"));
    declared::call(&obj, "setGo", &[false.into()]);
    assert_equals(
        php_array![
            "foo" => "foo",
            "bar" => "bar",
            "baz" => true,
            "fooBar" => "foobar",
            "camelCase" => "camelcase",
            "object" => Value::Null,
            "go" => false,
        ],
        &norm(
            &normalizer,
            &Value::Object(obj),
            Some("any"),
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testObjectClassResolver() {
    declared::declare();
    let class = features("ObjectDummy");
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        object_class_resolver: Some(php2rs_rustfony_serializer::php::Callback::object(
            move |_| Ok(Value::from(class.as_str())),
        )),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let obj = filled_object_dummy(&local("ProxyObjectDummy"));
    assert_equals(
        php_array![
            "foo" => "foo",
            "bar" => "bar",
            "baz" => true,
            "fooBar" => "foobar",
            "camelCase" => "camelcase",
            "object" => Value::Null,
            "go" => Value::Null,
        ],
        &norm(
            &normalizer,
            &Value::Object(obj),
            Some("any"),
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeStdClass() {
    let (normalizer, _serializer) = normalizer();
    let o1 = StdClass::object(php_array!["foo" => "f", "bar" => "b"]);
    assert_eq!(
        Value::Array(php_array!["foo" => "f", "bar" => "b"]),
        norm(&normalizer, &o1, None, &PhpArray::new())
    );
    let o2 = StdClass::object(php_array!["baz" => "baz"]);
    assert_eq!(
        Value::Array(php_array!["baz" => "baz"]),
        norm(&normalizer, &o2, None, &PhpArray::new())
    );
}

#[test]
fn testNotNormalizableValueInvalidType() {
    let (normalizer, _serializer) = normalizer();
    let error = crate::normalizer::support::expect_error(
        denorm(
            &normalizer,
            php_array!["initialized" => php_array!["not a string"]],
            &features("TypedPropertiesObject"),
            Some("array"),
            &PhpArray::new(),
        ),
        "NotNormalizableValueException",
        Some(
            "Expected argument of type \"string\", \"array\" given at property path \"initialized\"",
        ),
    );
    let php2rs_rustfony_serializer::exception::Class::NotNormalizableValue(details) = &error.class
    else {
        panic!("a NotNormalizableValueException: {error:?}");
    };
    assert_eq!(Some(vec!["string".to_owned()]), details.expected_types);
}

#[test]
fn testNormalizeWithoutSerializerSet() {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let empty = || Value::Array(PhpArray::new());
    crate::normalizer::support::expect_error(
        normalizer.normalize(
            &declared::value(
                &local("ObjectConstructorDummy"),
                &[empty(), empty(), empty()],
            ),
            None,
            &PhpArray::new(),
        ),
        "LogicException",
        Some(
            "Cannot normalize attribute \"foo\" because the injected serializer is not a normalizer.",
        ),
    );
}

#[test]
fn testNormalizeWithIgnoreAttributeAndPrivateProperties() {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    assert_eq!(
        Value::Array(php_array!["foo" => "foo"]),
        norm(
            &normalizer,
            &declared::value(
                &local("ObjectDummyWithIgnoreAttributeAndPrivateProperty"),
                &[]
            ),
            None,
            &PhpArray::new()
        ),
    );
}

#[test]
fn testDenormalizeWithIgnoreAttributeAndPrivateProperties() {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let class = local("ObjectDummyWithIgnoreAttributeAndPrivateProperty");
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "set", "ignore" => "set", "private" => "set"],
        &class,
        None,
        &PhpArray::new(),
    )
    .unwrap();
    let expected = declared::new(&class, &[]);
    write(&expected, "foo", "set");
    assert_equals(Value::Object(expected), &obj);
}

/// `new ObjectNormalizer(new ClassMetadataFactory(new AttributeLoader()))`.
fn attribute_normalizer() -> ObjectNormalizer {
    declared::declare();
    ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap()
}

fn plain() -> ObjectNormalizer {
    declared::declare();
    ObjectNormalizer::new(ObjectNormalizerArgs::default()).unwrap()
}

#[test]
fn testObjectNormalizerWithAttributeLoaderAndObjectHasStaticProperty() {
    use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyKind};
    let normalizer = attribute_normalizer();
    let name = declared::anonymous(
        "/work/upstream/symfony/serializer/Tests/Normalizer/ObjectNormalizerTest.php",
        1449,
    );
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let mut foo = declared::declared_property(
            &name,
            "foo",
            php2rs_compatibility_tools::value::reflection::Visibility::Public,
            Some("string"),
        );
        foo.kind = PropertyKind::Static;
        declared::define(
            ClassInfo::new(&name).property(foo),
            &[],
            php2rs_rustfony_serializer::php::attribute::ClassAttributes::default(),
        );
    }
    assert_eq!(
        Value::Array(PhpArray::new()),
        norm(
            &normalizer,
            &declared::value(&name, &[]),
            None,
            &PhpArray::new()
        )
    );
}

#[test]
fn testDenormalizeDoesNotMixUpAttributesOfClassesWithSimilarNames() {
    denorm(
        &plain(),
        php_array!["Lineid" => 1],
        &local("Order"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    let line = denorm(
        &plain(),
        php_array!["id" => 5],
        &local("OrderLine"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(Value::from(5), read(&line, "id"));
}

#[test]
fn testNormalizeDoesNotMixUpAttributesOfClassesWithSimilarNames() {
    declared::declare();
    let factory = class_metadata_factory();
    let with_factory = || {
        ObjectNormalizer::new(ObjectNormalizerArgs {
            class_metadata_factory: Some(factory.clone()),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap()
    };
    norm(
        &with_factory(),
        &declared::value(&local("Order"), &[]),
        None,
        &PhpArray::new(),
    );
    let line = declared::new(&local("OrderLine"), &[]);
    write(&line, "id", 5);
    assert_eq!(
        Value::Array(php_array!["id" => 5]),
        norm(
            &with_factory(),
            &Value::Object(line),
            None,
            &PhpArray::new()
        )
    );
}

/// `getNormalizerForAccessors($accessorPrefixes)`.
fn get_normalizer_for_accessors(accessor_prefixes: Option<&[&str]>) -> ObjectNormalizer {
    use symfony_property_info::extractor::reflection_extractor::{
        ALLOW_MAGIC_GET, ALLOW_MAGIC_SET, ALLOW_PUBLIC,
    };
    declared::declare();
    let prefixes = accessor_prefixes.map_or_else(
        || {
            symfony_property_info::extractor::reflection_extractor::DEFAULT_ACCESSOR_PREFIXES
                .iter()
                .map(|p| (*p).to_owned())
                .collect()
        },
        |p| p.iter().map(|p| (*p).to_owned()).collect(),
    );
    let mut builder = symfony_property_access::PropertyAccessorBuilder::default();
    builder.set_read_info_extractor(Some(Arc::new(ReflectionExtractor::new(
        Some(vec![]),
        Some(prefixes),
        None,
        false,
        ALLOW_PUBLIC,
        None,
        ALLOW_MAGIC_GET | ALLOW_MAGIC_SET,
    ))));
    ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        property_accessor: Some(Arc::new(builder.get_property_accessor())),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap()
}

/// An extractor written before `PropertyNameExtractorInterface` existed.
#[derive(Debug)]
struct WithoutPropertyNames;

impl symfony_property_info::PropertyAccessExtractor for WithoutPropertyNames {
    fn is_readable(
        &self,
        _: &str,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> TypeInfoResult<Option<bool>> {
        Ok(Some(true))
    }

    fn is_writable(
        &self,
        _: &str,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> TypeInfoResult<Option<bool>> {
        Ok(Some(true))
    }
}

impl symfony_property_info::PropertyListExtractor for WithoutPropertyNames {
    fn get_properties(
        &self,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> TypeInfoResult<Option<Vec<String>>> {
        Ok(None)
    }
}

impl php2rs_rustfony_serializer::normalizer::object_normalizer::ObjectInfoExtractor
    for WithoutPropertyNames
{
}

#[test]
fn testNormalizeWithAnExtractorThatDoesNotExtractPropertyNames() {
    declared::declare();
    let normalizer = component(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            property_info_extractor: Some(Arc::new(WithoutPropertyNames)),
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    );
    let _serializer = serializer(vec![normalizer.clone()]);

    let obj = new_object_dummy();
    declared::call(&obj, "setFoo", &["foo".into()]);
    write(&obj, "bar", "bar");

    let data =
        support::normalize(&normalizer, &Value::Object(obj), None, &PhpArray::new()).unwrap();
    let data = data.as_array().unwrap();

    assert_eq!(Some(&Value::from("foo")), data.get(&"foo".into()));
    assert_eq!(Some(&Value::from("bar")), data.get(&"bar".into()));
}

/// `assertSame($expected, $actual)` of an array.
#[track_caller]
fn assert_same(expected: PhpArray, actual: &Value) {
    assert!(Value::Array(expected).identical(actual), "{actual:?}");
}

#[test]
fn testNormalizeContainingWithAccessorsAttribute() {
    let normalizer = get_normalizer_for_accessors(None);
    let object = declared::value(
        &declared::fixture("ContainingWithAccessorsDummy"),
        &["Alice".into(), 5.into(), true.into()],
    );
    assert_same(
        php_array!["name" => "Alice", "priority" => 5, "active" => true],
        &norm(&normalizer, &object, None, &PhpArray::new()),
    );
}

#[test]
fn testDenormalizeContainingWithAccessorsAttribute() {
    let normalizer = get_normalizer_for_accessors(None);
    let object = denorm(
        &normalizer,
        php_array!["name" => "Bob", "priority" => 3],
        &declared::fixture("ContainingWithAccessorsDummy"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(Value::from("Bob"), call(&object, "retrieveName"));
    assert_eq!(Value::from(3), call(&object, "currentPriority"));
}

#[test]
fn testNormalizeWithMethodNamesSimilarToAccessors() {
    let normalizer = get_normalizer_for_accessors(None);
    let object = declared::value(&local("ObjectWithAccessorishMethods"), &[]);
    let data = norm(&normalizer, &object, None, &PhpArray::new());
    assert_eq!(Value::Bool(false), call(&object, "isAccessorishCalled"));
    assert_eq!(
        Value::Array(php_array![
            "accessorishCalled" => false,
            "tell" => true,
            "class" => true,
            "responsibility" => true,
            123 => 321,
        ]),
        data
    );
}

fn strings(values: &[&str]) -> Vec<Value> {
    values.iter().map(|v| Value::from(*v)).collect()
}

#[test]
fn testNormalizeObjectWithPublicPropertyAccessorPrecedence() {
    let normalizer = get_normalizer_for_accessors(None);
    let object = declared::value(
        &local("ObjectWithPropertyAndAllAccessorMethods"),
        &strings(&["foo"]),
    );
    assert_eq!(
        Value::Array(php_array!["foo" => "foo"]),
        norm(&normalizer, &object, None, &PhpArray::new())
    );
}

/// The checks of testNormalizeObjectWithPropertyAndAccessorMethodsWithSameName
/// and testNormalizeChildExtendsObjectWithPropertyAndAccessorSameName.
fn check_property_and_accessor_same_name(class: &str) {
    let accessors = get_normalizer_for_accessors(None);
    let object = declared::value(
        class,
        &strings(&["foo", "getFoo", "canFoo", "hasFoo", "isFoo"]),
    );
    let normalized = norm(&accessors, &object, None, &PhpArray::new());
    assert_eq!(
        Value::Array(php_array![
            "getFoo" => "getFoo",
            "canFoo" => "canFoo",
            "hasFoo" => "hasFoo",
            "isFoo" => "isFoo",
            "foo" => "getFoo",
        ]),
        normalized
    );

    let (this_normalizer, _serializer) = normalizer();
    let denormalized = this_normalizer
        .denormalize(normalized, class, None, &PhpArray::new())
        .unwrap();
    assert_eq!(Value::from("getFoo"), call(&denormalized, "getFoo"));
    assert_eq!(Value::from("foo"), read(&object, "foo"));
    assert_eq!(Value::from("getFoo"), read(&denormalized, "foo"));
    assert_eq!(Value::from("hasFoo"), call(&denormalized, "hasFoo"));
    assert_eq!(Value::from("canFoo"), call(&denormalized, "canFoo"));
    assert_eq!(Value::from("isFoo"), call(&denormalized, "isFoo"));
}

#[test]
fn testNormalizeObjectWithPropertyAndAccessorMethodsWithSameName() {
    check_property_and_accessor_same_name(&local("ObjectWithPropertyAndAccessorSameName"));
}

#[test]
fn testNormalizeChildExtendsObjectWithPropertyAndAccessorSameName() {
    check_property_and_accessor_same_name(&local(
        "ChildExtendsObjectWithPropertyAndAccessorSameName",
    ));
}

#[test]
fn testNormalizeChildWithPropertySameAsParentMethod() {
    let normalizer = get_normalizer_for_accessors(None);
    let object = declared::value(
        &local("ChildWithPropertySameAsParentMethod"),
        &strings(&["foo"]),
    );
    assert_eq!(
        Value::Array(php_array!["foo" => "foo"]),
        norm(&normalizer, &object, None, &PhpArray::new())
    );
}

#[test]
fn testNormalizeObjectWithMethodSameNameAsProperty() {
    let normalizer = attribute_normalizer();
    let object = declared::value(
        &local("ObjectWithMethodSameNameThanProperty"),
        &[true.into()],
    );
    assert_eq!(
        Value::Array(php_array!["shouldDoThing" => true]),
        norm(&normalizer, &object, None, &PhpArray::new())
    );
    assert_eq!(
        Value::Array(php_array!["shouldDoThing" => true]),
        norm(&normalizer, &object, None, &php_array!["groups" => "foo"])
    );
    assert_eq!(
        Value::Array(PhpArray::new()),
        norm(&normalizer, &object, None, &php_array!["groups" => "bar"])
    );
}

#[test]
fn testIgnoreAttributeOnMethodWithSameNameAsProperty() {
    let normalizer = attribute_normalizer();
    let object = declared::value(
        &local("ObjectWithIgnoredMethodSameNameAsProperty"),
        &strings(&["should_be_ignored", "should_be_serialized"]),
    );
    assert_eq!(
        Value::Array(php_array!["visible" => "should_be_serialized"]),
        norm(&normalizer, &object, None, &PhpArray::new())
    );
}

#[test]
fn testIgnoreAttributeOnMethodWithSameNameAsPropertyWithGroups() {
    let normalizer = attribute_normalizer();
    let object = declared::value(
        &local("ObjectWithIgnoredMethodSameNameAsPropertyWithGroups"),
        &strings(&["ignored", "visible_default", "visible_group"]),
    );
    assert_eq!(
        Value::Array(
            php_array!["visibleDefault" => "visible_default", "visibleGroup" => "visible_group"]
        ),
        norm(&normalizer, &object, None, &PhpArray::new())
    );
    assert_eq!(
        Value::Array(php_array!["visibleGroup" => "visible_group"]),
        norm(
            &normalizer,
            &object,
            None,
            &php_array!["groups" => php_array!["group1"]]
        )
    );
}

#[test]
fn testIgnoreAttributeOnGetterWithSameNameAsProperty() {
    let normalizer = attribute_normalizer();
    let object = declared::value(&local("ObjectWithIgnoredGetterSameNameAsProperty"), &[]);
    assert_eq!(
        Value::Array(php_array!["name" => "foo"]),
        norm(&normalizer, &object, None, &PhpArray::new())
    );
}

#[test]
fn testPrecedenceOfAccessorMethods() {
    let default_normalizer = get_normalizer_for_accessors(None);
    let swapped_normalizer = get_normalizer_for_accessors(Some(&["has", "is"]));
    let isser_hasser = declared::value(
        &local("ObjectWithPropertyIsserAndHasser"),
        &strings(&["foo"]),
    );
    let hasser_isser = declared::value(
        &local("ObjectWithPropertyHasserAndIsser"),
        &strings(&["foo"]),
    );

    let expected_is = Value::Array(php_array!["foo" => "isFoo"]);
    assert_eq!(
        expected_is,
        norm(&default_normalizer, &isser_hasser, None, &PhpArray::new())
    );
    assert_eq!(
        expected_is,
        norm(&default_normalizer, &hasser_isser, None, &PhpArray::new())
    );

    let expected_has = Value::Array(php_array!["foo" => "hasFoo"]);
    assert_eq!(
        expected_has,
        norm(&swapped_normalizer, &isser_hasser, None, &PhpArray::new())
    );
    assert_eq!(
        expected_has,
        norm(&swapped_normalizer, &hasser_isser, None, &PhpArray::new())
    );
}

/// `new class { ... }` at `line`: each private `bool` property with an
/// attribute of the component, and the method of the same name that
/// returns it.
fn accessor_named_class(line: u32, properties: &[(&str, bool, &str, &str)]) -> Value {
    use php2rs_compatibility_tools::value::reflection::{ClassInfo, Visibility};
    use php2rs_rustfony_serializer::php::attribute::{Attribute, ClassAttributes};

    declared::declare();
    let name = declared::anonymous(
        "/work/upstream/symfony/serializer/Tests/Normalizer/ObjectNormalizerTest.php",
        line,
    );
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let mut info = ClassInfo::new(&name);
        let mut attributes = ClassAttributes::default();
        let mut bodies: Vec<(&str, declared::RustBody)> = Vec::new();
        for (property, value, attribute, argument) in properties {
            info = info.property(anon_property(
                &name,
                property,
                Visibility::Private,
                Some("bool"),
                Some((*value).into()),
            ));
            attributes.properties.push((
                (*property).to_owned(),
                vec![Attribute::new(
                    &format!("Symfony\\Component\\Serializer\\Attribute\\{attribute}"),
                    php_array![*argument],
                )],
            ));
            let body: declared::RustBody = match *property {
                "getReady" => |this, _| this.get("getReady"),
                "hasAnswers" => |this, _| this.get("hasAnswers"),
                "canSubscribe" => |this, _| this.get("canSubscribe"),
                _ => |this, _| this.get("isActive"),
            };
            bodies.push((property, body));
        }
        for (property, ..) in properties {
            info = info.method(declared::signature(&name, &format!("{property}(): bool")));
        }
        declared::define(info, &bodies, attributes);
    }
    declared::value(&name, &[])
}

#[test]
fn testSerializedNamesOnPropertiesNamedLikeAccessors() {
    let object = accessor_named_class(
        1811,
        &[
            ("getReady", false, "SerializedName", "get_ready"),
            ("hasAnswers", true, "SerializedName", "has_answers"),
            ("canSubscribe", false, "SerializedName", "can_subscribe"),
            ("isActive", true, "SerializedName", "is_active"),
        ],
    );
    assert_same(
        php_array![
            "get_ready" => false,
            "has_answers" => true,
            "can_subscribe" => false,
            "is_active" => true,
        ],
        &norm(
            &metadata_aware_normalizer(),
            &object,
            None,
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testSerializedPathOnPropertyNamedLikeItsAccessor() {
    let object = accessor_named_class(
        1857,
        &[("isActive", true, "SerializedPath", "[flags][active]")],
    );
    assert_same(
        php_array!["flags" => php_array!["active" => true]],
        &norm(&attribute_normalizer(), &object, None, &PhpArray::new()),
    );
}

/// `new ObjectNormalizer($classMetadataFactory, new
/// MetadataAwareNameConverter($classMetadataFactory))`.
fn metadata_aware_normalizer() -> ObjectNormalizer {
    declared::declare();
    let factory = class_metadata_factory();
    ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(factory.clone()),
        name_converter: Some(Arc::new(MetadataAwareNameConverter::new(factory, None))),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap()
}

#[test]
fn testIsserPrefersBaseNameWhenNoCollision() {
    let object = declared::value(&local("ObjectWithIsPrefixedPropertyOnly"), &[true.into()]);
    assert_eq!(
        Value::Array(php_array!["published" => true]),
        norm(&plain(), &object, None, &PhpArray::new())
    );
}

#[test]
fn testIsserKeepsPrefixWhenBaseNameCollides() {
    let object = declared::value(
        &local("ObjectWithIsPrefixedPropertyAndPublishedGetter"),
        &[true.into(), "live".into()],
    );
    assert_equals(
        php_array!["published" => "live", "isPublished" => true],
        &norm(&plain(), &object, None, &PhpArray::new()),
    );
}

#[test]
fn testIsserKeepsPrefixWhenPublicPropertyCollidesWithoutGetter() {
    let object = declared::value(
        &local("ObjectWithIsserAndPublicPropertyNoGetter"),
        &[true.into(), "live".into()],
    );
    assert_equals(
        php_array!["isPublished" => true, "published" => "live"],
        &norm(&plain(), &object, None, &PhpArray::new()),
    );
}

/// `new ObjectWithIsPrefixedPropertiesAndSetters(true, false)`.
fn is_prefixed_with_setters() -> Value {
    declared::value(
        &local("ObjectWithIsPrefixedPropertiesAndSetters"),
        &[true.into(), false.into()],
    )
}

#[test]
fn testNormalizeDoesNotAddAttributesForSetters() {
    assert_same(
        php_array!["published" => true, "children" => false],
        &norm(
            &plain(),
            &is_prefixed_with_setters(),
            None,
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeDoesNotAddAttributesForWithAccessorsSetters() {
    let object = declared::value(&local("ObjectWithAccessorsSetterOnIsPrefixedProperty"), &[]);
    assert_same(
        php_array!["enabled" => true],
        &norm(&plain(), &object, None, &PhpArray::new()),
    );
}

#[test]
fn testNormalizeWithAPropertyInfoExtractorWithoutPropertyNameExtractors() {
    declared::declare();
    let extractor = || Arc::new(ReflectionExtractor::default());
    let property_info_extractor = PropertyInfoExtractor::new(
        vec![extractor()],
        vec![extractor()],
        vec![],
        vec![extractor()],
        vec![extractor()],
    );
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_info_extractor: Some(Arc::new(property_info_extractor)),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    assert_same(
        php_array!["published" => true, "children" => false],
        &norm(
            &normalizer,
            &is_prefixed_with_setters(),
            None,
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeKeepsTheConventionalNamesOfGettersWithAcronyms() {
    let object = declared::value(&local("ObjectWithAcronymGetters"), &[]);
    assert_same(
        php_array!["uRL" => "https://symfony.com", "iD" => 42],
        &norm(&plain(), &object, None, &PhpArray::new()),
    );
    assert_same(
        php_array!["uRL" => "https://symfony.com", "identifier" => 42],
        &norm(
            &metadata_aware_normalizer(),
            &object,
            None,
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeIgnoresMethodsWithUppercaseAccessorPrefixes() {
    let object = declared::value(&local("ObjectWithUppercaseAccessorPrefixes"), &[]);
    assert_same(
        PhpArray::new(),
        &norm(&plain(), &object, None, &PhpArray::new()),
    );
}

#[test]
fn testNormalizeWithAccessorsOnGettersWithUppercaseLetters() {
    let object = declared::value(
        &local("ObjectWithAccessorsOnGettersWithUppercaseLetters"),
        &[],
    );
    assert_same(
        php_array!["url" => "https://symfony.com", "isbn" => "978-2-1234-5680-3"],
        &norm(&plain(), &object, None, &PhpArray::new()),
    );
}

#[test]
fn testIsserWithPublicPropertyCollision() {
    let object = declared::value(
        &local("ObjectWithPublicPublishedPropertyAndIsser"),
        &strings(&["live"]),
    );
    assert_eq!(
        Value::Array(php_array!["published" => true]),
        norm(&plain(), &object, None, &PhpArray::new())
    );
}

#[test]
fn testIsserWithPrivatePropertyNoMethodNamedProperty() {
    let object = declared::value(&local("ObjectWithPrivatePublishedAndIsser"), &[true.into()]);
    assert_eq!(
        Value::Array(php_array!["published" => true]),
        norm(&plain(), &object, None, &PhpArray::new())
    );
}

fn discriminator_normalizer(
    name_converter: Option<
        Arc<dyn php2rs_rustfony_serializer::name_converter::NameConverterInterface>,
    >,
    factory: Arc<ClassMetadataFactory>,
) -> ObjectNormalizer {
    declared::declare();
    ObjectNormalizer::new(ObjectNormalizerArgs {
        class_discriminator_resolver: Some(Arc::new(
            php2rs_rustfony_serializer::mapping::ClassDiscriminatorFromClassMetadata::new(
                factory.clone(),
            ),
        )),
        class_metadata_factory: Some(factory),
        name_converter,
        ..ObjectNormalizerArgs::default()
    })
    .unwrap()
}

#[test]
fn testDiscriminatorWithAllowExtraAttributesFalse() {
    let normalizer = discriminator_normalizer(None, class_metadata_factory());
    let obj = denorm(
        &normalizer,
        php_array!["type" => "type_a"],
        &local("DiscriminatorDummyInterface"),
        None,
        &php_array!["allow_extra_attributes" => false],
    )
    .unwrap();
    assert_eq!(
        local("DiscriminatorDummyTypeA"),
        obj.as_object().unwrap().class()
    );
}

#[test]
fn testDiscriminatorTypePropertyRenamedByNameConverter() {
    let normalizer = discriminator_normalizer(
        Some(Arc::new(
            php2rs_rustfony_serializer::name_converter::CamelCaseToSnakeCaseNameConverter::new(
                None, true,
            ),
        )),
        class_metadata_factory(),
    );
    let serializer = serializer(vec![component(normalizer)]);
    let object = declared::new(&local("CamelCaseDiscriminatorDummyTypeA"), &[]);
    write(&object, "someValue", "foo");
    let object = Value::Object(object);

    let data = serializer
        .normalize(&object, None, &PhpArray::new())
        .unwrap();
    assert_eq!(
        Value::Array(php_array!["object_type" => "type_a", "some_value" => "foo"]),
        data
    );

    let base = local("CamelCaseDiscriminatorDummy");
    assert_equals(
        object.clone(),
        &serializer
            .denormalize(data.clone(), &base, None, &PhpArray::new())
            .unwrap(),
    );
    assert_equals(
        object,
        &serializer
            .denormalize(
                data,
                &base,
                None,
                &php_array!["allow_extra_attributes" => false],
            )
            .unwrap(),
    );
}

/// Runs `f`, which triggers `$message` once.
#[track_caller]
fn expect_deprecation<T>(message: &str, f: impl FnOnce() -> T) -> T {
    let (result, deprecations) = symfony_deprecation_contracts::collect(f);
    let messages: Vec<_> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message))
        .collect();
    assert_eq!(vec![message], messages);
    result
}

#[test]
fn testDiscriminatorTypePropertyFromItsPhpName() {
    let normalizer = discriminator_normalizer(
        Some(Arc::new(
            php2rs_rustfony_serializer::name_converter::CamelCaseToSnakeCaseNameConverter::new(
                None, true,
            ),
        )),
        class_metadata_factory(),
    );
    let serializer = serializer(vec![component(normalizer)]);
    let object = declared::new(&local("CamelCaseDiscriminatorDummyTypeA"), &[]);
    write(&object, "someValue", "foo");

    let result = expect_deprecation(
        "Since symfony/serializer 8.2: Denormalizing the \"objectType\" property of class \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\CamelCaseDiscriminatorDummyTypeA\" from its PHP name is deprecated and the key will be ignored in 9.0, use the \"object_type\" key instead.",
        || {
            serializer.denormalize(
                php_array!["objectType" => "type_a", "some_value" => "foo"].into(),
                &local("CamelCaseDiscriminatorDummy"),
                None,
                &PhpArray::new(),
            )
        },
    );
    assert_equals(Value::Object(object), &result.unwrap());
}

#[test]
fn testDiscriminatorTypePropertyWithSerializedName() {
    let factory = class_metadata_factory();
    let normalizer = discriminator_normalizer(
        Some(Arc::new(MetadataAwareNameConverter::new(
            factory.clone(),
            None,
        ))),
        factory,
    );
    let serializer = serializer(vec![component(normalizer)]);
    let data = serializer
        .normalize(
            &declared::value(&local("SerializedNameDiscriminatorDummyTypeA"), &[]),
            None,
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(Value::Array(php_array!["@kind" => "type_a"]), data);
    let obj = serializer
        .denormalize(
            data,
            &local("SerializedNameDiscriminatorDummy"),
            None,
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(
        local("SerializedNameDiscriminatorDummyTypeA"),
        obj.as_object().unwrap().class()
    );
}

fn snake_case_normalizer() -> ObjectNormalizer {
    declared::declare();
    ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        name_converter: Some(Arc::new(
            php2rs_rustfony_serializer::name_converter::CamelCaseToSnakeCaseNameConverter::new(
                None, true,
            ),
        )),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap()
}

#[test]
fn testNameConverterWithWrongCaseAndAllowExtraAttributesFalse() {
    let normalizer = snake_case_normalizer();
    let context = php_array!["allow_extra_attributes" => false];
    let result = denorm(
        &normalizer,
        php_array!["some_camel_case_property" => 1],
        &local("NameConverterTestDummy"),
        None,
        &context,
    )
    .unwrap();
    assert_eq!(Value::from(1), read(&result, "someCamelCaseProperty"));

    crate::normalizer::support::expect_error(
        denorm(
            &normalizer,
            php_array!["someCamelCaseProperty" => 1],
            &local("NameConverterTestDummy"),
            None,
            &context,
        ),
        "ExtraAttributesException",
        Some("someCamelCaseProperty"),
    );
}

#[test]
fn testNameConverterDoesNotDeprecateRawKeysThatAreNotDenormalized() {
    let normalizer = snake_case_normalizer();
    let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
        denorm(
            &normalizer,
            php_array![
                "some_camel_case_property" => 1,
                "otherCamelCaseProperty" => 2,
                "ignoredCamelCaseProperty" => 3,
                "unknownCamelCaseProperty" => 4,
            ],
            &local("NameConverterRawKeyDummy"),
            None,
            &php_array!["groups" => php_array!["a"]],
        )
    });
    let result = result.unwrap();
    assert!(deprecations.is_empty(), "{deprecations:?}");
    assert_eq!(Value::from(1), read(&result, "someCamelCaseProperty"));
    assert_eq!(Value::from(0), read(&result, "otherCamelCaseProperty"));
    assert_eq!(Value::from(0), read(&result, "ignoredCamelCaseProperty"));
}

#[test]
fn testNameConverterWithRawKeyIsDeprecated() {
    let normalizer = snake_case_normalizer();
    let result = expect_deprecation(
        "Since symfony/serializer 8.2: Denormalizing the \"someCamelCaseProperty\" property of class \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\NameConverterRawKeyDummy\" from its PHP name is deprecated and the key will be ignored in 9.0, use the \"some_camel_case_property\" key instead.",
        || {
            denorm(
                &normalizer,
                php_array!["someCamelCaseProperty" => 1],
                &local("NameConverterRawKeyDummy"),
                None,
                &php_array!["groups" => php_array!["a"]],
            )
        },
    )
    .unwrap();
    assert_eq!(Value::from(1), read(&result, "someCamelCaseProperty"));
}

#[test]
fn testNameConverterWithWrongCaseAndAllowExtraAttributesTrue() {
    let normalizer = snake_case_normalizer();
    let context = php_array!["allow_extra_attributes" => true];
    let result = expect_deprecation(
        "Since symfony/serializer 8.2: Denormalizing the \"someCamelCaseProperty\" property of class \"Symfony\\Component\\Serializer\\Tests\\Normalizer\\NameConverterTestDummy\" from its PHP name is deprecated and the key will be ignored in 9.0, use the \"some_camel_case_property\" key instead.",
        || {
            denorm(
                &normalizer,
                php_array!["someCamelCaseProperty" => 999],
                &local("NameConverterTestDummy"),
                None,
                &context,
            )
        },
    )
    .unwrap();
    assert_eq!(Value::from(0), read(&result, "someCamelCaseProperty"));
    let result = denorm(
        &normalizer,
        php_array!["some_camel_case_property" => 42],
        &local("NameConverterTestDummy"),
        None,
        &context,
    )
    .unwrap();
    assert_eq!(Value::from(42), read(&result, "someCamelCaseProperty"));
}

/// `$normalizer = new ObjectNormalizer($classMetadataFactory); $serializer
/// = new Serializer([$normalizer]); $normalizer->setSerializer($serializer);`
fn attribute_normalizer_with_serializer() -> (Component, Arc<Serializer>) {
    let normalizer = component(attribute_normalizer());
    let serializer = serializer(vec![normalizer.clone()]);
    (normalizer, serializer)
}

#[test]
fn testNormalizeObjectWithGroupsAndIsPrefixedProperty() {
    let (normalizer, _serializer) = attribute_normalizer_with_serializer();
    let object = declared::value(
        &declared::fixture("Attributes\\GroupDummyWithIsPrefixedProperty"),
        &[],
    );
    let without_groups =
        crate::normalizer::support::normalize(&normalizer, &object, None, &PhpArray::new())
            .unwrap();
    assert!(
        without_groups
            .as_array()
            .unwrap()
            .contains_key(&php2rs_compatibility_tools::value::Key::from("something"))
    );
    let with_groups = crate::normalizer::support::normalize(
        &normalizer,
        &object,
        None,
        &php_array!["groups" => php_array!["test"]],
    )
    .unwrap();
    assert!(
        with_groups
            .as_array()
            .unwrap()
            .contains_key(&php2rs_compatibility_tools::value::Key::from("something"))
    );
}

#[test]
fn testNormalizeObjectWithGroupsAndIsPrefixedPropertyWithCollision() {
    let (normalizer, _serializer) = attribute_normalizer_with_serializer();
    let object = declared::value(
        &local("GroupDummyWithIsPrefixedPropertyAndPublishedGetter"),
        &[],
    );
    let with_groups = crate::normalizer::support::normalize(
        &normalizer,
        &object,
        None,
        &php_array!["groups" => php_array!["test"]],
    )
    .unwrap();
    let with_groups = with_groups.as_array().unwrap();
    assert!(with_groups.contains_key(&php2rs_compatibility_tools::value::Key::from("isPublished")));
    assert!(!with_groups.contains_key(&php2rs_compatibility_tools::value::Key::from("published")));
}

#[test]
fn testSkipVoidNeverReturnTypeAccessors() {
    let (normalizer, _serializer) = normalizer();
    let data = norm(
        &normalizer,
        &declared::value(&declared::fixture("VoidNeverReturnTypeDummy"), &[]),
        None,
        &PhpArray::new(),
    );
    let data = data.as_array().unwrap();
    assert!(
        data.contains_key(&php2rs_compatibility_tools::value::Key::from(
            "normalProperty"
        ))
    );
    assert!(
        !data.contains_key(&php2rs_compatibility_tools::value::Key::from(
            "voidProperty"
        ))
    );
    assert!(
        !data.contains_key(&php2rs_compatibility_tools::value::Key::from(
            "neverProperty"
        ))
    );
    assert_equals(
        "value",
        data.get(&php2rs_compatibility_tools::value::Key::from(
            "normalProperty",
        ))
        .unwrap(),
    );
}

/// A property of an anonymous class: `[visibility] [type] $name = default`.
fn anon_property(
    class: &str,
    name: &str,
    visibility: php2rs_compatibility_tools::value::reflection::Visibility,
    ty: Option<&str>,
    default: Option<Value>,
) -> php2rs_compatibility_tools::value::reflection::PropertyInfo {
    let info = declared::declared_property(class, name, visibility, ty);
    match default {
        Some(default) => info.default_value(default),
        None if ty.is_none() => info.default_value(Value::Null),
        None => info,
    }
}

/// `new class { ... }` at `line` of ObjectNormalizerTest.php: its
/// properties (class name given) and methods (signature, body).
fn anon(
    line: u32,
    properties: impl Fn(&str) -> Vec<php2rs_compatibility_tools::value::reflection::PropertyInfo>,
    methods: &[(&str, declared::RustBody)],
) -> String {
    let name = declared::anonymous(
        "/work/upstream/symfony/serializer/Tests/Normalizer/ObjectNormalizerTest.php",
        line,
    );
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let mut info = php2rs_compatibility_tools::value::reflection::ClassInfo::new(&name);
        for property in properties(&name) {
            info = info.property(property);
        }
        let mut bodies = Vec::new();
        for (signature, body) in methods {
            let method = declared::signature(&name, signature);
            bodies.push((method.name.clone(), *body));
            info = info.method(method);
        }
        let bodies: Vec<(&str, declared::RustBody)> =
            bodies.iter().map(|(n, b)| (n.as_str(), *b)).collect();
        declared::define(
            info,
            &bodies,
            php2rs_rustfony_serializer::php::attribute::ClassAttributes::default(),
        );
    }
    name
}

/// `$this->{$property}[] = $value;`
fn append(
    this: &declared::This<'_>,
    property: &str,
    value: Value,
) -> std::result::Result<(), php2rs_compatibility_tools::value::Thrown> {
    let mut list = this.get(property)?.as_array().cloned().unwrap_or_default();
    list.push(value).expect("a next index");
    this.set(property, Value::Array(list))
}

/// `$this->{$property}[$name] = $value;`
fn set_entry(
    this: &declared::This<'_>,
    property: &str,
    name: &Value,
    value: Value,
) -> std::result::Result<(), php2rs_compatibility_tools::value::Thrown> {
    let mut list = this.get(property)?.as_array().cloned().unwrap_or_default();
    list.insert(
        php2rs_compatibility_tools::value::Key::from_value(name).expect("a key"),
        value,
    );
    this.set(property, Value::Array(list))
}

fn populate(object: &php2rs_compatibility_tools::value::Object, data: PhpArray, extra: &PhpArray) {
    let mut context = php_array!["object_to_populate" => Value::Object(object.clone())];
    for (key, value) in extra.iter() {
        context.insert(key.clone(), value.clone());
    }
    denorm(&plain(), data, object.class(), Some("json"), &context).unwrap();
}

fn populate_without_format(
    object: &php2rs_compatibility_tools::value::Object,
    data: PhpArray,
    extra: &PhpArray,
) {
    let mut context = php_array!["object_to_populate" => Value::Object(object.clone())];
    for (key, value) in extra.iter() {
        context.insert(key.clone(), value.clone());
    }
    denorm(&plain(), data, object.class(), None, &context).unwrap();
}

use php2rs_compatibility_tools::value::reflection::Visibility::{
    Private as PRIVATE, Public as PUBLIC,
};

#[test]
fn testIgnoredAttributesCannotBeWrittenThroughSetterAliases() {
    declared::declare();
    let class = anon(
        1879,
        |c| {
            vec![
                anon_property(c, "barData", PRIVATE, Some("int"), Some(0.into())),
                anon_property(c, "bazData", PUBLIC, Some("int"), Some(0.into())),
            ]
        },
        &[
            ("setBarData(int value): void", |this, args| {
                this.set("barData", args[0].clone()).map(|()| Value::Null)
            }),
            ("getBarData(): int", |this, _| this.get("barData")),
        ],
    );
    let object = declared::new(&class, &[]);
    populate_without_format(
        &object,
        php_array!["bArDaTa" => 42, "bar_data" => 43, "bar data" => 44, "bazData" => 21],
        &php_array!["ignored_attributes" => php_array!["barData"]],
    );
    assert_eq!(Value::from(0), declared::call(&object, "getBarData", &[]));
    assert_eq!(Value::from(21), declared::get(&object, "bazData"));
}

#[test]
fn testIgnoredAttributesCannotBeWrittenThroughAdderAliases() {
    declared::declare();
    let class = anon(
        1905,
        |c| {
            vec![anon_property(
                c,
                "lineItems",
                PRIVATE,
                Some("array"),
                Some(PhpArray::new().into()),
            )]
        },
        &[
            ("addLineItem(string item): void", |this, args| {
                append(this, "lineItems", args[0].clone()).map(|()| Value::Null)
            }),
            ("removeLineItem(string item): void", |_, _| Ok(Value::Null)),
            ("getLineItems(): array", |this, _| this.get("lineItems")),
        ],
    );
    let object = declared::new(&class, &[]);
    populate_without_format(
        &object,
        php_array!["lInEiTeMs" => php_array!["item"]],
        &php_array!["ignored_attributes" => php_array!["lineItems"]],
    );
    assert_eq!(
        Value::Array(PhpArray::new()),
        declared::call(&object, "getLineItems", &[])
    );
}

#[test]
fn testIgnoredAttributesKeepOtherMagicProperties() {
    declared::declare();
    let class = anon(
        1933,
        |c| {
            vec![anon_property(
                c,
                "values",
                PUBLIC,
                Some("array"),
                Some(PhpArray::new().into()),
            )]
        },
        &[("__set(string name, mixed value): void", |this, args| {
            set_entry(this, "values", &args[0], args[1].clone()).map(|()| Value::Null)
        })],
    );
    let object = declared::new(&class, &[]);
    populate_without_format(
        &object,
        php_array!["barData" => 42, "BarData" => 43, "bazData" => 21],
        &php_array!["ignored_attributes" => php_array!["barData"]],
    );
    assert_eq!(
        Value::Array(php_array!["BarData" => 43, "bazData" => 21]),
        declared::get(&object, "values")
    );
}

#[test]
fn testIgnoredAttributesKeepCaseSensitiveProperties() {
    declared::declare();
    let class = anon(
        1952,
        |c| {
            vec![
                anon_property(c, "barData", PUBLIC, Some("int"), Some(0.into())),
                anon_property(c, "bArDaTa", PUBLIC, Some("int"), Some(0.into())),
            ]
        },
        &[],
    );
    let object = declared::new(&class, &[]);
    populate_without_format(
        &object,
        php_array!["barData" => 42, "bArDaTa" => 21],
        &php_array!["ignored_attributes" => php_array!["barData"]],
    );
    assert_eq!(Value::from(0), declared::get(&object, "barData"));
    assert_eq!(Value::from(21), declared::get(&object, "bArDaTa"));
}

#[test]
fn testIgnoredAttributesKeepSingularAndPluralProperties() {
    declared::declare();
    let class = anon(
        1968,
        |c| {
            vec![
                anon_property(c, "category", PUBLIC, Some("?string"), Some(Value::Null)),
                anon_property(
                    c,
                    "categories",
                    PUBLIC,
                    Some("array"),
                    Some(PhpArray::new().into()),
                ),
            ]
        },
        &[
            ("setCategory(?string category): void", |this, args| {
                this.set("category", args[0].clone()).map(|()| Value::Null)
            }),
            ("addCategory(string category): void", |this, args| {
                append(this, "categories", args[0].clone()).map(|()| Value::Null)
            }),
            ("removeCategory(string category): void", |_, _| {
                Ok(Value::Null)
            }),
        ],
    );
    let object = declared::new(&class, &[]);
    populate_without_format(
        &object,
        php_array!["category" => "main", "categories" => php_array!["a"]],
        &php_array!["ignored_attributes" => php_array!["category"]],
    );
    assert_eq!(Value::Null, declared::get(&object, "category"));
    assert_eq!(
        Value::Array(php_array!["a"]),
        declared::get(&object, "categories")
    );

    populate_without_format(
        &object,
        php_array!["category" => "main", "categories" => php_array!["b"]],
        &php_array!["ignored_attributes" => php_array!["categories"]],
    );
    assert_eq!(Value::from("main"), declared::get(&object, "category"));
    assert_eq!(
        Value::Array(php_array!["a"]),
        declared::get(&object, "categories")
    );
}

#[test]
fn testMetadataIsAppliedToTheRightValue() {
    let normalizer = attribute_normalizer();
    assert_eq!(
        Value::Array(php_array!["name" => "John", "foo" => 42, "hello" => "Hello i am John"]),
        norm(
            &normalizer,
            &declared::value(&local("ObjectWithMetadata"), &[]),
            None,
            &PhpArray::new()
        )
    );
}

#[test]
fn testDenormalizeWithAlreadyInstantiatedObject() {
    let (normalizer, _serializer) = normalizer();
    let nested = declared::value(&declared::fixture("DummyFirstChildQuux"), &["foo".into()]);
    let obj = denorm(
        &normalizer,
        php_array!["nested" => nested.clone()],
        &declared::fixture("DummyWithObjectConstructor"),
        Some("any"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(
        declared::fixture("DummyWithObjectConstructor"),
        obj.as_object().unwrap().class()
    );
    let actual = read(&obj, "nested");
    assert!(php2rs_compatibility_tools::value::value::same_object(
        nested.as_object().unwrap(),
        actual.as_object().unwrap()
    ));
    assert_eq!(Value::from("foo"), call(&actual, "getValue"));
}

/// `$class::$name`, from the recorded constants (own, then inherited).
fn class_constant(class: &str, name: &str) -> Value {
    let mut current = Some(class.to_owned());
    while let Some(class) = current {
        let entry = symfony_type_info::class_table::get(&class).expect("a declared class");
        if let Some((_, value)) = entry.source.constants.iter().find(|(n, _)| n == name) {
            return value.clone();
        }
        current = entry.info.parent().map(str::to_owned);
    }
    panic!("no constant {name}")
}

#[rstest]
#[case::wildcard_group(php_array!["*"])]
#[case::no_group(PhpArray::new())]
fn testNormalizeConcreteDiscriminatorMapClassKeepsOwnAttributesOnly(#[case] groups: PhpArray) {
    let normalizer = attribute_normalizer();
    let context = php_array!["groups" => groups];
    let base = local("ObjectNormalizerDiscriminatorBase");
    let sub = local("ObjectNormalizerDiscriminatorSub");
    let mut expected = PhpArray::new();
    expected.insert("foo", class_constant(&base, "FOO"));
    expected.insert("type", class_constant(&base, "TYPE"));
    assert_eq!(
        Value::Array(expected),
        norm(&normalizer, &declared::value(&base, &[]), None, &context)
    );
    let mut expected = PhpArray::new();
    expected.insert("bar", class_constant(&sub, "BAR"));
    expected.insert("foo", class_constant(&base, "FOO"));
    expected.insert("type", class_constant(&sub, "TYPE"));
    assert_eq!(
        Value::Array(expected),
        norm(&normalizer, &declared::value(&sub, &[]), None, &context)
    );
}

#[test]
fn testDenormalizeConcreteDiscriminatorMapBaseClassAllowsMappedAttributes() {
    let normalizer = attribute_normalizer();
    let sub = local("ObjectNormalizerDiscriminatorSub");
    let mut data = PhpArray::new();
    data.insert("type", class_constant(&sub, "TYPE"));
    data.insert("foo", "FOO".into());
    data.insert("bar", "BAR".into());
    let denormalized = denorm(
        &normalizer,
        data,
        &local("ObjectNormalizerDiscriminatorBase"),
        None,
        &php_array!["groups" => php_array!["*"]],
    )
    .unwrap();
    assert_eq!(sub, denormalized.as_object().unwrap().class());
    assert_eq!(Value::from("FOO"), read(&denormalized, "foo"));
    assert_eq!(Value::from("BAR"), read(&denormalized, "bar"));
}

#[test]
fn testDenormalizeNestedDiscriminatorMapWithoutExtraAttributes() {
    let normalizer = attribute_normalizer();
    let denormalized = denorm(
        &normalizer,
        php_array!["type" => "sub", "nested_type" => "sub_sub", "foo" => "FOO", "bar" => "BAR", "baz" => "BAZ"],
        &local("NestedDiscriminatorBase"),
        None,
        &php_array!["allow_extra_attributes" => false],
    )
    .unwrap();
    assert_eq!(
        local("NestedDiscriminatorSubSub"),
        denormalized.as_object().unwrap().class()
    );
    assert_eq!(Value::from("FOO"), read(&denormalized, "foo"));
    assert_eq!(Value::from("BAR"), read(&denormalized, "bar"));
    assert_eq!(Value::from("BAZ"), read(&denormalized, "baz"));
}

#[test]
fn testDenormalizeDiscriminatorMapWithUnrestrictedMappedClass() {
    let normalizer = attribute_normalizer();
    let denormalized = denorm(
        &normalizer,
        php_array!["type" => "plain", "bar" => "BAR"],
        &local("DiscriminatorWithIgnoredAttribute"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(
        local("DiscriminatorWithoutIgnoredAttribute"),
        denormalized.as_object().unwrap().class()
    );
    assert_eq!(Value::from("BAR"), read(&denormalized, "bar"));
}

#[test]
fn testDenormalizeDiscriminatorMapKeepsIgnoredAttributes() {
    let normalizer = attribute_normalizer();
    let denormalized = denorm(
        &normalizer,
        php_array!["type" => "ignoring", "foo" => "FOO", "hidden" => "HIDDEN"],
        &local("DiscriminatorWithIgnoredAttribute"),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(
        local("DiscriminatorWithIgnoredAttribute"),
        denormalized.as_object().unwrap().class()
    );
    assert_eq!(Value::from("FOO"), read(&denormalized, "foo"));
    assert_eq!(Value::from("hidden"), read(&denormalized, "hidden"));
}

#[test]
fn testDenormalizeReadonlyConstructorParameters() {
    let denormalized = denorm(
        &attribute_normalizer(),
        php_array!["foo" => "FOO", "bar" => "BAR"],
        &local("ReadonlyConstructorDummy"),
        None,
        &php_array!["allow_extra_attributes" => false],
    )
    .unwrap();
    assert_eq!(Value::from("FOO"), read(&denormalized, "foo"));
    assert_eq!(Value::from("BAR"), read(&denormalized, "bar"));
}

#[test]
fn testDenormalizeReadonlyConstructorParametersWithConstructorExtractionDisabled() {
    support::expect_error(
        denorm(
            &attribute_normalizer(),
            php_array!["foo" => "FOO", "bar" => "BAR"],
            &local("ReadonlyConstructorDummy"),
            None,
            &php_array!["enable_constructor_extraction" => false],
        ),
        "MissingConstructorArgumentsException",
        None,
    );
}

#[test]
fn testDenormalizeReadonlyPropertyNotInTheConstructorOfTheChildClass() {
    support::expect_error(
        denorm(
            &attribute_normalizer(),
            php_array!["foo" => "FOO", "baz" => "BAZ"],
            &local("ReadonlyConstructorChildDummy"),
            None,
            &php_array!["allow_extra_attributes" => false],
        ),
        "ExtraAttributesException",
        Some("Extra attributes are not allowed (\"foo\" is unknown)."),
    );
}

#[test]
fn testDenormalizeIgnoresUndeclaredPropertyPathIndexWithMagicSetter() {
    declared::declare();
    let class = anon(
        2102,
        |c| {
            vec![anon_property(
                c,
                "values",
                PUBLIC,
                None,
                Some(PhpArray::new().into()),
            )]
        },
        &[("__set(name, value): void", |_, _| Ok(Value::Null))],
    );
    let object = declared::new(&class, &[]);
    populate(
        &object,
        php_array!["values[first]" => "foo"],
        &php_array!["ignored_attributes" => php_array!["values"]],
    );
    assert_eq!(
        Value::Array(PhpArray::new()),
        declared::get(&object, "values")
    );
}

#[test]
fn testDenormalizeWritesPublicPropertyRatherThanMethodOfSameName() {
    declared::declare();
    let class = anon(
        2120,
        |c| {
            vec![
                anon_property(c, "refund", PUBLIC, None, Some(false.into())),
                anon_property(c, "refunded", PUBLIC, None, Some(false.into())),
            ]
        },
        &[("refund(notify)", |this, _| {
            this.set("refunded", true.into()).map(|()| Value::Null)
        })],
    );
    let object = declared::new(&class, &[]);
    populate(&object, php_array!["refund" => true], &PhpArray::new());
    assert_eq!(Value::Bool(true), declared::get(&object, "refund"));
    assert_eq!(Value::Bool(false), declared::get(&object, "refunded"));
}

#[test]
fn testDenormalizeWritesMagicPropertyRatherThanMethodOfSameName() {
    declared::declare();
    let class = anon(
        2140,
        |c| {
            vec![
                anon_property(c, "data", PUBLIC, None, Some(PhpArray::new().into())),
                anon_property(c, "deleted", PUBLIC, None, Some(false.into())),
            ]
        },
        &[
            ("__set(name, value): void", |this, args| {
                set_entry(this, "data", &args[0], args[1].clone()).map(|()| Value::Null)
            }),
            ("delete(confirm)", |this, _| {
                this.set("deleted", true.into()).map(|()| Value::Null)
            }),
        ],
    );
    let object = declared::new(&class, &[]);
    populate(&object, php_array!["delete" => true], &PhpArray::new());
    assert_eq!(
        Value::Array(php_array!["delete" => true]),
        declared::get(&object, "data")
    );
    assert_eq!(Value::Bool(false), declared::get(&object, "deleted"));
}

/// `++$this->calls;`
fn increment_calls(
    this: &declared::This<'_>,
    _: &[Value],
) -> std::result::Result<Value, php2rs_compatibility_tools::value::Thrown> {
    let calls = php2rs_compatibility_tools::value::ops::to_int(&this.get("calls")?);
    this.set("calls", Value::Int(calls + 1))?;
    Ok(Value::Null)
}

#[test]
fn testDenormalizeDoesNotCallMethodNamedAfterConstructorArgument() {
    declared::declare();
    let class = anon(
        2165,
        |c| {
            vec![
                anon_property(c, "calls", PUBLIC, None, Some(0.into())),
                anon_property(c, "amount", PRIVATE, None, None),
            ]
        },
        &[
            ("__construct(amount)", |this, args| {
                this.set("amount", args[0].clone()).map(|()| Value::Null)
            }),
            ("amount(multiplier)", increment_calls),
        ],
    );
    let object = declared::new(&class, &[1.into()]);
    populate(&object, php_array!["amount" => 2], &PhpArray::new());
    assert_eq!(Value::from(0), declared::get(&object, "calls"));
}

#[test]
fn testDenormalizeDoesNotCallMethodNamedAfterAdder() {
    declared::declare();
    let class = anon(
        2189,
        |c| {
            vec![anon_property(
                c,
                "calls",
                PUBLIC,
                None,
                Some(PhpArray::new().into()),
            )]
        },
        &[
            ("addRefund(refund)", |this, _| {
                append(this, "calls", "addRefund".into()).map(|()| Value::Null)
            }),
            ("removeRefund(refund)", |this, _| {
                append(this, "calls", "removeRefund".into()).map(|()| Value::Null)
            }),
            ("refund(amount)", |this, _| {
                append(this, "calls", "refund".into()).map(|()| Value::Null)
            }),
        ],
    );
    let object = declared::new(&class, &[]);
    populate(&object, php_array!["refund" => 5], &PhpArray::new());
    assert_eq!(
        Value::Array(PhpArray::new()),
        declared::get(&object, "calls")
    );
}

#[test]
fn testDenormalizeCallsMethodOfSameNameWhenGetterSetterExtractionIsEnabled() {
    declared::declare();
    let class = anon(
        2217,
        |c| {
            vec![anon_property(
                c,
                "calls",
                PUBLIC,
                None,
                Some(PhpArray::new().into()),
            )]
        },
        &[("refund(amount)", |this, args| {
            append(this, "calls", args[0].clone()).map(|()| Value::Null)
        })],
    );
    let object = declared::new(&class, &[]);
    populate(
        &object,
        php_array!["refund" => 5],
        &php_array!["enable_getter_setter_extraction" => true],
    );
    assert_eq!(Value::Array(php_array![5]), declared::get(&object, "calls"));
}

/// The `createMock(PropertyInfoExtractorInterface)` of
/// testNormalizeWithDisabledMagicMethodsExtractionInContext: `isReadable`
/// is expected once and answers `false`.
#[derive(Debug, Default)]
struct IsReadableExtractorMock {
    calls: std::sync::Mutex<Vec<(String, String, Option<i64>)>>,
}

impl symfony_property_info::PropertyAccessExtractor for IsReadableExtractorMock {
    fn is_readable(
        &self,
        class: &str,
        property: &str,
        context: &symfony_property_info::Context,
    ) -> TypeInfoResult<Option<bool>> {
        assert_eq!(
            symfony_property_info::Context {
                enable_magic_methods_extraction: Some(0),
                ..symfony_property_info::Context::default()
            },
            *context
        );
        self.calls.lock().unwrap().push((
            class.to_owned(),
            property.to_owned(),
            context.enable_magic_methods_extraction,
        ));
        Ok(Some(false))
    }

    fn is_writable(
        &self,
        _: &str,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> TypeInfoResult<Option<bool>> {
        panic!("isWritable() is not expected");
    }
}

impl symfony_property_info::PropertyListExtractor for IsReadableExtractorMock {
    fn get_properties(
        &self,
        _: &str,
        _: &symfony_property_info::Context,
    ) -> TypeInfoResult<Option<Vec<String>>> {
        Ok(None)
    }
}

impl php2rs_rustfony_serializer::normalizer::object_normalizer::ObjectInfoExtractor
    for IsReadableExtractorMock
{
}

/// The `createMock(PropertyAccessorInterface)`: `isReadable` is expected
/// once and answers `false`.
#[derive(Debug, Default)]
struct IsReadableAccessorMock {
    calls: std::sync::Mutex<Vec<(String, String)>>,
}

impl symfony_property_access::PropertyAccessorInterface for IsReadableAccessorMock {
    fn set_value(
        &self,
        _: &mut Value,
        _: symfony_property_access::PathArg<'_>,
        _: Value,
    ) -> std::result::Result<(), symfony_property_access::Error> {
        panic!("setValue() is not expected");
    }

    fn get_value(
        &self,
        _: &Value,
        _: symfony_property_access::PathArg<'_>,
    ) -> std::result::Result<Value, symfony_property_access::Error> {
        panic!("getValue() is not expected");
    }

    fn is_writable(
        &self,
        _: &Value,
        _: symfony_property_access::PathArg<'_>,
    ) -> std::result::Result<bool, symfony_property_access::Error> {
        panic!("isWritable() is not expected");
    }

    fn is_readable(
        &self,
        object_or_array: &Value,
        property_path: symfony_property_access::PathArg<'_>,
    ) -> std::result::Result<bool, symfony_property_access::Error> {
        let symfony_property_access::PathArg::String(path) = property_path else {
            panic!("a string path");
        };
        let class = object_or_array
            .as_object()
            .map_or_else(String::new, |o| o.class().to_owned());
        self.calls.lock().unwrap().push((class, path.to_owned()));
        Ok(false)
    }
}

#[test]
fn testNormalizeWithDisabledMagicMethodsExtractionInContext() {
    declared::declare();
    let property_info_extractor = Arc::new(IsReadableExtractorMock::default());
    let property_accessor = Arc::new(IsReadableAccessorMock::default());
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        property_accessor: Some(property_accessor.clone()),
        property_info_extractor: Some(property_info_extractor.clone()),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let class = local("ObjectWithGroupedMagicGetPrivateProperty");
    assert_eq!(
        Value::Array(PhpArray::new()),
        norm(
            &normalizer,
            &declared::value(&class, &[]),
            None,
            &php_array!["groups" => php_array!["read"], "enable_magic_methods_extraction" => 0],
        )
    );
    assert_eq!(
        vec![(class.clone(), "foo".to_owned(), Some(0))],
        *property_info_extractor.calls.lock().unwrap()
    );
    assert_eq!(
        vec![(class, "foo".to_owned())],
        *property_accessor.calls.lock().unwrap()
    );
}

#[test]
fn testDeepObjectToPopulateDoesNotCallMethodNamedAfterUntypedAttribute() {
    declared::declare();
    let class = anon(
        810,
        |c| {
            vec![
                anon_property(c, "data", PUBLIC, None, Some(PhpArray::new().into())),
                anon_property(c, "loggedOut", PUBLIC, None, Some(false.into())),
            ]
        },
        &[
            ("__set(name, value): void", |this, args| {
                set_entry(this, "data", &args[0], args[1].clone()).map(|()| Value::Null)
            }),
            ("logout()", |this, _| {
                this.set("loggedOut", true.into()).map(|()| Value::Null)
            }),
        ],
    );
    let object = declared::new(&class, &[]);
    let extractors: [Option<Arc<dyn symfony_property_info::PropertyTypeExtractor>>; 2] =
        [None, Some(Arc::new(ReflectionExtractor::default()))];
    for property_type_extractor in extractors {
        let normalizer = object_normalizer(ObjectNormalizerArgs {
            property_type_extractor,
            ..ObjectNormalizerArgs::default()
        });
        let _serializer = serializer(vec![normalizer.clone()]);
        crate::normalizer::support::denormalize(
            &normalizer,
            php_array!["logout" => php_array!["foo" => "bar"]],
            &class,
            None,
            &php_array!["object_to_populate" => Value::Object(object.clone()), "deep_object_to_populate" => true],
        )
        .unwrap();
    }
    assert_eq!(Value::Bool(false), declared::get(&object, "loggedOut"));
    assert_eq!(
        Value::Array(php_array!["logout" => php_array!["foo" => "bar"]]),
        declared::get(&object, "data")
    );
}

#[test]
fn testDeepObjectToPopulateReadsThroughMethodNamedAfterTypedAttribute() {
    declared::declare();
    let inner = declared::new(&local("ObjectInner"), &[]);
    write(&inner, "bar", "bar");
    let class = anon(
        843,
        |c| vec![anon_property(c, "inner", PRIVATE, None, None)],
        &[
            (
                "__construct(Symfony\\Component\\Serializer\\Tests\\Normalizer\\ObjectInner inner)",
                |this, args| this.set("inner", args[0].clone()).map(|()| Value::Null),
            ),
            (
                "inner(): Symfony\\Component\\Serializer\\Tests\\Normalizer\\ObjectInner",
                |this, _| this.get("inner"),
            ),
            (
                "setInner(Symfony\\Component\\Serializer\\Tests\\Normalizer\\ObjectInner inner): void",
                |this, args| this.set("inner", args[0].clone()).map(|()| Value::Null),
            ),
        ],
    );
    let object = declared::new(&class, &[Value::Object(inner.clone())]);
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
        ..ObjectNormalizerArgs::default()
    });
    let _serializer = serializer(vec![normalizer.clone()]);
    crate::normalizer::support::denormalize(
        &normalizer,
        php_array!["inner" => php_array!["foo" => "foo"]],
        &class,
        None,
        &php_array!["object_to_populate" => Value::Object(object.clone()), "deep_object_to_populate" => true],
    )
    .unwrap();
    let actual = declared::call(&object, "inner", &[]);
    assert!(php2rs_compatibility_tools::value::value::same_object(
        &inner,
        actual.as_object().unwrap()
    ));
    assert_eq!(Value::from("foo"), declared::get(&inner, "foo"));
    assert_eq!(Value::from("bar"), declared::get(&inner, "bar"));
}

#[test]
fn testDenormalizeIgnoresUndeclaredPropertyPath() {
    let dummy = declared::new(&local("ObjectOuter"), &[]);
    declared::call(
        &dummy,
        "setInner",
        &[declared::value(&local("ObjectInner"), &[])],
    );
    let obj = denorm(
        &plain(),
        php_array!["inner.foo" => "foo"],
        &local("ObjectOuter"),
        Some("json"),
        &php_array!["object_to_populate" => Value::Object(dummy)],
    )
    .unwrap();
    assert_eq!(Value::Null, read(&call(&obj, "getInner"), "foo"));
}

#[test]
fn testDenormalizeIgnoresUndeclaredPropertyPathIndex() {
    let obj = denorm(
        &plain(),
        php_array!["values[first]" => "foo"],
        &local("ObjectWithArrayProperty"),
        Some("json"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(Value::Array(PhpArray::new()), read(&obj, "values"));
}

#[test]
fn testDoesntHaveIssuesWithUnionConstTypes() {
    declared::declare();
    let extractor = Arc::new(PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(symfony_property_info::extractor::PhpStanExtractor::default()),
            Arc::new(PhpDocExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    ));
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(extractor),
        ..ObjectNormalizerArgs::default()
    });
    let serializer = serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        Arc::new(php2rs_rustfony_serializer::normalizer::DateTimeNormalizer::new(&PhpArray::new())),
        normalizer,
    ]);
    // `new class { public const TEST = 'me'; /** @var self::*|null */ public $foo; }`
    let file = "/work/upstream/symfony/serializer/Tests/Normalizer/ObjectNormalizerTest.php";
    let class = declared::anonymous(file, 1126);
    if !php2rs_rustfony_serializer::php::class_exists(&class) {
        let info = php2rs_compatibility_tools::value::reflection::ClassInfo::new(&class)
            .property(anon_property(&class, "foo", PUBLIC, None, None));
        let source = symfony_type_info::class_table::ClassSource {
            file_name: Some(file.to_owned()),
            property_doc_comments: vec![("foo".to_owned(), "/** @var self::*|null */".to_owned())],
            constants: vec![("TEST".to_owned(), Value::from("me"))],
            ..Default::default()
        };
        declared::define_with_source(
            info,
            &[],
            php2rs_rustfony_serializer::php::attribute::ClassAttributes::default(),
            source,
        );
    }
    let obj = serializer
        .denormalize(
            php_array!["foo" => "bar"].into(),
            &class,
            None,
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(Value::from("bar"), read(&obj, "foo"));
}

/// `new ClassMetadataFactory(new YamlFileLoader(__DIR__.'/../Fixtures/$file'))`.
fn yaml_factory(file: &str) -> Arc<ClassMetadataFactory> {
    let path = declared::upstream_tests().join("Fixtures").join(file);
    Arc::new(ClassMetadataFactory::new(Arc::new(
        php2rs_rustfony_serializer::mapping::loader::YamlFileLoader::new(
            path.display().to_string(),
        )
        .unwrap(),
    )))
}

/// `new ObjectNormalizer($classMetadataFactory, new
/// MetadataAwareNameConverter($classMetadataFactory))` over the YAML file.
fn property_path_normalizer(file: &str) -> ObjectNormalizer {
    declared::declare();
    let factory = yaml_factory(file);
    ObjectNormalizer::new(ObjectNormalizerArgs {
        name_converter: Some(Arc::new(MetadataAwareNameConverter::new(
            factory.clone(),
            None,
        ))),
        class_metadata_factory: Some(factory),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap()
}

/// `new ObjectNormalizer($classMetadataFactory)` over the YAML file.
fn property_path_normalizer_without_name_converter(file: &str) -> ObjectNormalizer {
    declared::declare();
    ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(yaml_factory(file)),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap()
}

const PROPERTY_PATH_MAPPING: &str = "property-path-mapping.yaml";
const PROPERTY_PATH_MAPPING_WITHOUT_GROUPS: &str = "property-path-mapping-without-groups.yaml";

fn outer_with_inner(inner_foo: Option<&str>) -> php2rs_compatibility_tools::value::Object {
    let inner = declared::new(&local("ObjectInner"), &[]);
    if let Some(value) = inner_foo {
        write(&inner, "foo", value);
    }
    let outer = declared::new(&local("ObjectOuter"), &[]);
    declared::call(&outer, "setInner", &[Value::Object(inner)]);
    outer
}

#[test]
fn testNormalizeWithPropertyPath() {
    let normalizer = property_path_normalizer(PROPERTY_PATH_MAPPING);
    let dummy = outer_with_inner(Some("foo"));
    assert_eq!(
        Value::Array(php_array!["inner_foo" => "foo"]),
        norm(
            &normalizer,
            &Value::Object(dummy),
            Some("json"),
            &php_array!["groups" => "read"]
        )
    );
}

#[test]
fn testNormalizeWithPropertyPathDoesNotDependOnTheFirstNormalizedObject() {
    let normalizer = property_path_normalizer(PROPERTY_PATH_MAPPING);
    let class = local("ObjectWithNullableInner");
    let error = normalizer
        .normalize(&declared::value(&class, &[]), Some("json"), &php_array!["groups" => "read"])
        .expect_err("Expected a \"Symfony\\Component\\PropertyAccess\\Exception\\UnexpectedTypeException\".");
    assert!(
        error.is_a("Symfony\\Component\\PropertyAccess\\Exception\\UnexpectedTypeException"),
        "{error:?}"
    );

    let dummy = declared::new(&class, &[]);
    let inner = declared::new(&local("ObjectInner"), &[]);
    write(&inner, "foo", "foo");
    write(&dummy, "inner", Value::Object(inner));
    assert_eq!(
        Value::Array(php_array!["inner_foo" => "foo"]),
        norm(
            &normalizer,
            &Value::Object(dummy),
            Some("json"),
            &php_array!["groups" => "read"]
        )
    );
}

#[test]
fn testNormalizeWithPropertyPathSkipsUninitializedPropertiesPerObject() {
    let normalizer = property_path_normalizer(PROPERTY_PATH_MAPPING);
    let class = local("ObjectWithUninitializedInner");
    let dummy = declared::new(&class, &[]);
    let inner = declared::new(&local("ObjectInner"), &[]);
    write(&inner, "foo", "foo");
    write(&dummy, "inner", Value::Object(inner));
    let context = php_array!["groups" => "read"];
    assert_eq!(
        Value::Array(PhpArray::new()),
        norm(
            &normalizer,
            &declared::value(&class, &[]),
            Some("json"),
            &context
        )
    );
    assert_eq!(
        Value::Array(php_array!["inner_foo" => "foo"]),
        norm(&normalizer, &Value::Object(dummy), Some("json"), &context)
    );
}

#[test]
fn testDenormalizeWithPropertyPath() {
    let normalizer = property_path_normalizer(PROPERTY_PATH_MAPPING);
    let dummy = outer_with_inner(None);
    let obj = denorm(
        &normalizer,
        php_array!["inner_foo" => "foo"],
        &local("ObjectOuter"),
        Some("json"),
        &php_array!["object_to_populate" => Value::Object(dummy), "groups" => "read"],
    )
    .unwrap();
    assert_equals(Value::Object(outer_with_inner(Some("foo"))), &obj);
}

#[test]
fn testDenormalizeWithPropertyPathIndex() {
    let normalizer = property_path_normalizer(PROPERTY_PATH_MAPPING);
    let obj = denorm(
        &normalizer,
        php_array!["first_value" => "foo"],
        &local("ObjectWithArrayProperty"),
        Some("json"),
        &php_array!["groups" => "read"],
    )
    .unwrap();
    assert_eq!(
        Value::Array(php_array!["first" => "foo"]),
        read(&obj, "values")
    );
}

#[test]
fn testDenormalizeWithPropertyPathAndWithoutGroups() {
    let normalizer = property_path_normalizer(PROPERTY_PATH_MAPPING_WITHOUT_GROUPS);
    let dummy = outer_with_inner(None);
    let obj = denorm(
        &normalizer,
        php_array!["inner_foo" => "foo"],
        &local("ObjectOuter"),
        Some("json"),
        &php_array!["object_to_populate" => Value::Object(dummy)],
    )
    .unwrap();
    assert_eq!(Value::from("foo"), read(&call(&obj, "getInner"), "foo"));
}

#[test]
fn testDenormalizeWithPropertyPathIndexAndWithoutGroups() {
    let normalizer = property_path_normalizer(PROPERTY_PATH_MAPPING_WITHOUT_GROUPS);
    let obj = denorm(
        &normalizer,
        php_array!["first_value" => "foo"],
        &local("ObjectWithArrayProperty"),
        Some("json"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(
        Value::Array(php_array!["first" => "foo"]),
        read(&obj, "values")
    );
}

#[test]
fn testDenormalizeIgnoresUndeclaredPropertyPathWithClassMetadata() {
    let normalizer = property_path_normalizer_without_name_converter(PROPERTY_PATH_MAPPING);
    let dummy = outer_with_inner(None);
    let obj = denorm(
        &normalizer,
        php_array!["inner.bar" => "bar"],
        &local("ObjectOuter"),
        Some("json"),
        &php_array!["object_to_populate" => Value::Object(dummy)],
    )
    .unwrap();
    assert_eq!(Value::Null, read(&call(&obj, "getInner"), "bar"));
}

#[test]
fn testDenormalizeIgnoresUndeclaredPropertyPathIndexWithClassMetadata() {
    let normalizer = property_path_normalizer_without_name_converter(PROPERTY_PATH_MAPPING);
    let obj = denorm(
        &normalizer,
        php_array!["values[second]" => "foo"],
        &local("ObjectWithArrayProperty"),
        Some("json"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(Value::Array(PhpArray::new()), read(&obj, "values"));
}

fn metadata_normalizer(default_context: PhpArray) -> Component {
    declared::declare();
    Arc::new(
        ObjectNormalizer::new(ObjectNormalizerArgs {
            class_metadata_factory: Some(Arc::new(ClassMetadataFactory::new(Arc::new(
                AttributeLoader::default(),
            )))),
            default_context,
            ..ObjectNormalizerArgs::default()
        })
        .unwrap(),
    )
}

#[test]
fn testMaxDepthHandlerInDefaultContext() {
    let handler = Callback::object(|args| {
        Ok(if args[2] == Value::from("bar") {
            Value::from("handler")
        } else {
            Value::Null
        })
    });
    let normalizer =
        metadata_normalizer(php_array!["enable_max_depth" => true, "max_depth_handler" => handler]);
    let _serializer = serializer(vec![normalizer.clone()]);

    let mut result = support::normalize(
        &normalizer,
        &Value::Object(max_depth::levels()),
        None,
        &PhpArray::new(),
    )
    .unwrap();
    for name in ["child", "child", "child", "bar"] {
        result = result
            .as_array()
            .and_then(|array| array.get(&name.into()))
            .cloned()
            .unwrap();
    }

    assert_eq!(Value::from("handler"), result);
}

/// `$normalizer->denormalize([$key => ['ROLE_ADMIN']], $class, null,
/// $context)->getCollection()`.
fn collection_written_through(class: &str, key: &str, context: &PhpArray) -> Value {
    let object = support::denormalize(
        &metadata_normalizer(PhpArray::new()),
        php_array![key => php_array!["ROLE_ADMIN"]],
        &local(class),
        None,
        context,
    )
    .unwrap();
    declared::call(object.as_object().unwrap(), "getCollection", &[])
}

/// `provideExcludedCollections()`.
#[rstest]
#[case::groups(
    "ObjectWithGroupedCollection",
    "role",
    php_array!["groups" => php_array!["user"]]
)]
#[case::ignored_attributes(
    "ObjectWithGroupedCollection",
    "role",
    php_array!["ignored_attributes" => php_array!["roles"]]
)]
#[case::ignore("ObjectWithIgnoredCollection", "role", PhpArray::new())]
#[case::irregular_plural(
    "ObjectWithGroupedPeople",
    "persons",
    php_array!["groups" => php_array!["user"]]
)]
#[case::property_named_after_the_adder(
    "ObjectWithRoleAndRoles",
    "role",
    php_array!["groups" => php_array!["user"]]
)]
fn testExcludedCollectionCannotBeWrittenThroughAnotherNameOfItsAdder(
    #[case] class: &str,
    #[case] key: &str,
    #[case] context: PhpArray,
) {
    assert_eq!(
        Value::from(php_array!["ROLE_USER"]),
        collection_written_through(class, key, &context)
    );
}

#[rstest]
#[case::no_name_is_excluded(
    "ObjectWithGroupedCollection",
    "role",
    php_array!["groups" => php_array!["user", "admin"]]
)]
// the name the adder is made of doesn't own the collection
#[case::name_of_the_adder(
    "ObjectWithGroupedCollection",
    "roles",
    php_array!["groups" => php_array!["admin"]]
)]
// a name that isn't a property doesn't own the collection of the property
#[case::not_a_property(
    "ObjectWithGroupedPeople",
    "people",
    php_array!["groups" => php_array!["admin"]]
)]
fn testCollectionCanBeWrittenThroughAnotherNameOfItsAdderWhenNoneIsExcluded(
    #[case] class: &str,
    #[case] key: &str,
    #[case] context: PhpArray,
) {
    assert_eq!(
        Value::from(php_array!["ROLE_USER", "ROLE_ADMIN"]),
        collection_written_through(class, key, &context)
    );
}

/// `$serializer->denormalize([$attribute => null],
/// NullablePropertiesWithNonNullablePhpDocDummy::class)`, with an
/// `ArrayDenormalizer` or not.
fn denormalize_null(attribute: &str, arrays: bool) -> Result<Value> {
    declared::declare();
    let extractor = PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(PhpDocExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    );
    let normalizer = object_normalizer(ObjectNormalizerArgs {
        property_type_extractor: Some(Arc::new(extractor)),
        ..ObjectNormalizerArgs::default()
    });
    let mut normalizers = vec![normalizer];
    if arrays {
        normalizers.insert(0, Arc::new(ArrayDenormalizer::default()));
    }
    let mut data = PhpArray::new();
    data.insert(attribute, Value::Null);
    serializer(normalizers).denormalize(
        data.into(),
        &local("NullablePropertiesWithNonNullablePhpDocDummy"),
        None,
        &PhpArray::new(),
    )
}

#[rstest]
#[case::object("object")]
#[case::array("array")]
#[case::int("int")]
#[case::setter("withSetter")]
fn testDenormalizeNullWhenOnlyTheNativeTypeIsNullable(#[case] attribute: &str) {
    let object = denormalize_null(attribute, true).unwrap();

    assert_eq!(Value::Null, read(&object, attribute));
}

#[rstest]
#[case::setter("withNonNullableSetter")]
#[case::untyped_property("untyped")]
fn testDenormalizeNullWhenTheNativeTypeIsNotNullable(#[case] attribute: &str) {
    assert_null_is_no_int(denormalize_null(attribute, false));
}

fn assert_null_is_no_int(result: Result<Value>) {
    let error = support::expect_error(result, "NotNormalizableValueException", None);
    assert!(
        error
            .get_message()
            .contains("must be one of \"int\" (\"null\" given)")
    );
}

#[test]
fn testDenormalizeNullWhenTheNativeTypeIsMixed() {
    assert_null_is_no_int(denormalize_null("mixed", false));
}

#[test]
fn testIsWritableCacheSkipsLongKeys() {
    let (normalizer, _serializer) = normalizer();
    let mut data = PhpArray::new();
    data.insert("a".repeat(100_000), "value".into());
    data.insert("foo", "bar".into());

    let dummy = denorm(
        &normalizer,
        data,
        &features("ObjectDummy"),
        None,
        &PhpArray::new(),
    )
    .unwrap();

    assert_eq!(Value::from("bar"), call(&dummy, "getFoo"));
    assert_eq!(1, normalizer.is_writable_cache_len());
}
