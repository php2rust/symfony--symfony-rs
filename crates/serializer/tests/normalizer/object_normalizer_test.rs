//! ObjectNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/ObjectNormalizerTest.php

use std::sync::Arc;

use php_value::object::StdClass;
use php_value::{PhpArray, Value, php_array};
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, ObjectNormalizer, ObjectNormalizerArgs,
    SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Component, Context, Result, SerializerComponent, Serializer};

use rstest::rstest;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};
use symfony_property_info::PropertyInfoExtractor;
use symfony_serializer::mapping::factory::ClassMetadataFactory;
use symfony_serializer::mapping::loader::AttributeLoader;
use symfony_serializer::name_converter::MetadataAwareNameConverter;
use symfony_serializer::normalizer::ArrayDenormalizer;

use crate::declared::{self, assert_equals};
use crate::normalizer::features::{
    attributes, cacheable_object_attributes, callbacks, circular_reference,
    constructor_arguments, context_metadata, filter_bool, groups, ignored_attributes, max_depth,
    object_to_populate, skip_null_values, skip_uninitialized_values, type_enforcement,
};
use crate::normalizer::support::{component, serializer};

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
    let serializer =
        Serializer::new(vec![Arc::new(StdClassNormalizer), component], vec![], PhpArray::new())
            .unwrap();
    (normalizer, serializer)
}

/// `setUp()`.
fn normalizer() -> (Arc<ObjectNormalizer>, Arc<Serializer>) {
    create_normalizer(ObjectNormalizerArgs::default())
}

fn new_object_dummy() -> php_value::Object {
    declared::new(&features("ObjectDummy"), &[])
}

#[test]
fn testNormalize() {
    let (normalizer, _serializer) = normalizer();
    let obj = new_object_dummy();
    let object = StdClass::object(PhpArray::new());
    declared::call(&obj, "setFoo", &["foo".into()]);
    php_value::reflection::engine::write_property(&obj, "bar", "bar".into()).unwrap();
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
    Arc::new(ClassMetadataFactory::new(Arc::new(AttributeLoader::default())))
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
    php_value::reflection::engine::write_property(&typed_props_object, "unInitialized", "value2".into())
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
    serializer(vec![Arc::new(ArrayDenormalizer::default()), normalizer.clone()]);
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
