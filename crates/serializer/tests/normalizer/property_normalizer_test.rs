//! PropertyNormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/PropertyNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::{ClassInfo, Visibility, engine};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::mapping::ClassDiscriminatorFromClassMetadata;
use php2rs_rustfony_serializer::mapping::factory::ClassMetadataFactory;
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::name_converter::{
    CamelCaseToSnakeCaseNameConverter, MetadataAwareNameConverter, NameConverterInterface,
};
use php2rs_rustfony_serializer::normalizer::abstract_object_normalizer::{
    DEEP_OBJECT_TO_POPULATE, DISABLE_TYPE_ENFORCEMENT,
};
use php2rs_rustfony_serializer::normalizer::date_time_normalizer::FORMAT_KEY;
use php2rs_rustfony_serializer::normalizer::property_normalizer::{
    NORMALIZE_PRIVATE, NORMALIZE_PROTECTED, NORMALIZE_PUBLIC, NORMALIZE_VISIBILITY,
};
use php2rs_rustfony_serializer::normalizer::{
    ArrayDenormalizer, COLLECT_DENORMALIZATION_ERRORS, DateTimeNormalizer, DenormalizerInterface,
    NormalizerInterface, PropertyNormalizer, PropertyNormalizerArgs,
};
use php2rs_rustfony_serializer::php::attribute::ClassAttributes;
use php2rs_rustfony_serializer::{Component, Error, Link, SerializerAwareInterface};
use rstest::rstest;
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};

use crate::declared::{self, assert_equals};
use crate::normalizer::features::{
    cacheable_object_attributes, callbacks, circular_reference, constructor_arguments, filter_bool,
    groups, ignored_attributes, max_depth, object_to_populate, skip_uninitialized_values,
    type_enforcement,
};
use crate::normalizer::stubs;
use crate::normalizer::support::{expect_error, serializer};

const FILE: &str = "/work/upstream/symfony/serializer/Tests/Normalizer/PropertyNormalizerTest.php";

/// `Tests\Normalizer\$name::class`, a class the test file declares.
fn local(name: &str) -> String {
    declared::class(&format!("Normalizer\\{name}"))
}

fn features(name: &str) -> String {
    declared::class(&format!("Normalizer\\Features\\{name}"))
}

fn new_normalizer(args: PropertyNormalizerArgs) -> Arc<PropertyNormalizer> {
    declared::declare();
    Arc::new(PropertyNormalizer::new(args).unwrap())
}

/// `createNormalizer()`: the normalizer with a serializer stub that is no
/// normalizer.
fn normalizer() -> Arc<PropertyNormalizer> {
    let normalizer = new_normalizer(PropertyNormalizerArgs::default());
    normalizer.set_serializer(Link::Strong(Arc::new(stubs::SerializerOnly)));
    normalizer
}

fn class_metadata_factory() -> Arc<ClassMetadataFactory> {
    Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )))
}

fn discriminator_normalizer() -> Arc<PropertyNormalizer> {
    let factory = class_metadata_factory();
    new_normalizer(PropertyNormalizerArgs {
        class_metadata_factory: Some(factory.clone()),
        class_discriminator_resolver: Some(Arc::new(ClassDiscriminatorFromClassMetadata::new(
            factory,
        ))),
        ..PropertyNormalizerArgs::default()
    })
}

/// `new PropertyInfoExtractor([], [new PhpDocExtractor(), new
/// ReflectionExtractor()])`.
fn phpdoc_reflection_extractor() -> Arc<PropertyInfoExtractor> {
    Arc::new(PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(PhpDocExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    ))
}

fn call(object: &Value, method: &str) -> Value {
    declared::call(object.as_object().unwrap(), method, &[])
}

fn read(object: &Value, name: &str) -> Value {
    engine::read_property(object.as_object().unwrap(), name).unwrap()
}

fn write(object: &Object, name: &str, value: impl Into<Value>) {
    engine::write_property(object, name, value.into()).unwrap();
}

fn norm(normalizer: &PropertyNormalizer, data: &Value, context: &PhpArray) -> Value {
    normalizer.normalize(data, Some("any"), context).unwrap()
}

fn denorm(
    normalizer: &PropertyNormalizer,
    data: impl Into<Value>,
    ty: &str,
    format: Option<&str>,
) -> Value {
    normalizer
        .denormalize(data.into(), ty, format, &PhpArray::new())
        .unwrap()
}

fn supports_normalization(normalizer: &PropertyNormalizer, data: &Value) -> bool {
    normalizer
        .supports_normalization(data, None, &PhpArray::new())
        .unwrap()
}

/// `$obj = new PropertyDummy(); $obj->foo = 'foo'; $obj->setBar('bar');
/// $obj->setCamelCase('camelcase');`
fn filled_property_dummy() -> Value {
    let obj = declared::new(&local("PropertyDummy"), &[]);
    write(&obj, "foo", "foo");
    declared::call(&obj, "setBar", &["bar".into()]);
    declared::call(&obj, "setCamelCase", &["camelcase".into()]);
    Value::Object(obj)
}

#[test]
fn testNormalize() {
    assert_equals(
        php_array!["foo" => "foo", "bar" => "bar", "camelCase" => "camelcase"],
        &norm(&normalizer(), &filled_property_dummy(), &PhpArray::new()),
    );
}

#[test]
fn testNormalizeObjectWithUninitializedProperties() {
    let normalizer = normalizer();
    assert_equals(
        php_array!["initializedProperty" => "defaultValue"],
        &norm(
            &normalizer,
            &declared::value(&declared::fixture("Php74Dummy"), &[]),
            &PhpArray::new(),
        ),
    );
}

#[test]
fn testNormalizeObjectWithUnsetProperties() {
    let normalizer = normalizer();
    let obj = declared::new(&local("PropertyDummy"), &[]);
    obj.property_store().unwrap().unset("foo");
    assert_equals(
        php_array!["bar" => Value::Null, "camelCase" => Value::Null],
        &norm(&normalizer, &Value::Object(obj), &PhpArray::new()),
    );
}

#[test]
fn testNormalizeObjectWithLazyProperties() {
    let normalizer = normalizer();
    let obj = declared::new(&local("LazyPropertyDummy"), &[]);
    obj.property_store().unwrap().unset("foo");
    assert_equals(
        php_array!["foo" => 123, "bar" => Value::Null, "camelCase" => Value::Null],
        &norm(&normalizer, &Value::Object(obj), &PhpArray::new()),
    );
}

/// `normalize($obj, 'any', ['normalize_visibility' => $visibility])` of
/// the filled `PropertyDummy`.
fn assert_visibility(visibility: i64, expected: PhpArray) {
    assert_equals(
        expected,
        &norm(
            &normalizer(),
            &filled_property_dummy(),
            &php_array![NORMALIZE_VISIBILITY => visibility],
        ),
    );
}

#[test]
fn testNormalizeOnlyPublic() {
    assert_visibility(NORMALIZE_PUBLIC, php_array!["foo" => "foo"]);
}

#[test]
fn testNormalizeOnlyProtected() {
    assert_visibility(NORMALIZE_PROTECTED, php_array!["camelCase" => "camelcase"]);
}

#[test]
fn testNormalizeOnlyPrivate() {
    assert_visibility(NORMALIZE_PRIVATE, php_array!["bar" => "bar"]);
}

#[test]
fn testNormalizePublicAndProtected() {
    assert_visibility(
        NORMALIZE_PUBLIC | NORMALIZE_PROTECTED,
        php_array!["foo" => "foo", "camelCase" => "camelcase"],
    );
}

#[test]
fn testDenormalize() {
    let normalizer = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo", "bar" => "bar"],
        &local("PropertyDummy"),
        Some("any"),
    );
    assert_equals("foo", &read(&obj, "foo"));
    assert_equals("bar", &call(&obj, "getBar"));
}

#[test]
fn testDenormalizeWithReadOnlyClass() {
    let normalizer = normalizer();
    let object = denorm(
        &normalizer,
        php_array!["parentProp" => "parentProp", "childProp" => "childProp"],
        &declared::fixture("ChildClassDummy"),
        Some("any"),
    );

    assert_eq!(Value::from("parentProp"), call(&object, "getParentProp"));
    assert_eq!(Value::from("childProp"), read(&object, "childProp"));
}

#[test]
fn testDenormalizeWithAsymmetricPropertyVisibility() {
    let normalizer = normalizer();
    let class = declared::fixture("SpecialBookDummy");
    let object = denorm(
        &normalizer,
        php_array!["title" => "life", "author" => "Santiago San Martin", "pubYear" => 2000],
        &class,
        Some("any"),
    );

    assert_eq!(Value::from("life"), read(&object, "title"));
    assert_eq!(Value::from("Santiago San Martin"), read(&object, "author"));
    assert_eq!(Value::Int(2000), call(&object, "getPubYear"));

    let updated = normalizer
        .denormalize(
            php_array!["title" => "updated", "author" => "Other Author", "pubYear" => 2025].into(),
            &class,
            Some("any"),
            &php_array!["object_to_populate" => object.clone()],
        )
        .unwrap();

    assert!(Object::ptr_eq(
        object.as_object().unwrap(),
        updated.as_object().unwrap()
    ));
    assert_eq!(Value::from("updated"), read(&updated, "title"));
    assert_eq!(Value::from("Other Author"), read(&updated, "author"));
    assert_eq!(Value::Int(2025), call(&updated, "getPubYear"));
}

#[test]
fn testNormalizeAndDenormalizeWithVirtualProperties() {
    let normalizer = normalizer();
    let class = declared::fixture("VirtualPropertiesDummy");
    assert_eq!(
        Value::from(php_array![
            "name" => "Alice",
            "readOnly" => "ALICE",
            "untypedNull" => Value::Null,
            "privateUntyped" => "secret",
        ]),
        norm(&normalizer, &declared::value(&class, &[]), &PhpArray::new()),
    );

    let object = denorm(
        &normalizer,
        php_array!["readOnly" => "IGNORED", "writeOnly" => "Bob"],
        &class,
        Some("any"),
    );

    assert_eq!(Value::from("Bob"), read(&object, "name"));
}

#[test]
fn testDenormalizeWriteOnlyVirtualPropertyWithDeepObjectToPopulate() {
    let normalizer = new_normalizer(PropertyNormalizerArgs {
        property_type_extractor: Some(Arc::new(ReflectionExtractor::default())),
        ..PropertyNormalizerArgs::default()
    });
    let class = declared::fixture("VirtualPropertiesDummy");
    let object = declared::new(&class, &[]);

    normalizer
        .denormalize(
            php_array!["writeOnly" => "Bob"].into(),
            &class,
            Some("any"),
            &php_array![
                "object_to_populate" => Value::Object(object.clone()),
                DEEP_OBJECT_TO_POPULATE => true,
            ],
        )
        .unwrap();

    assert_eq!(Value::from("Bob"), read(&Value::Object(object), "name"));
}

#[test]
fn testDenormalizeWithVirtualDiscriminatorProperty() {
    let normalizer = discriminator_normalizer();

    let object = denorm(
        &normalizer,
        php_array!["type" => "virtual", "name" => "Rex"],
        &declared::fixture("VirtualDiscriminatorDummy"),
        None,
    );

    assert_eq!(Value::from("Rex"), read(&object, "name"));
}

/// `new class extends \ArrayObject { public $untypedNull; public
/// $untypedValue = 'hello'; }` at line 254.
fn array_object_subclass() -> String {
    let name = declared::anonymous(FILE, 254);
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        let info = ClassInfo::new(&name)
            .property(declared::declared_property(
                &name,
                "untypedNull",
                Visibility::Public,
                None,
            ))
            .property(
                declared::declared_property(&name, "untypedValue", Visibility::Public, None)
                    .default_value(Value::from("hello")),
            )
            .extends_name("ArrayObject");
        declared::define(info, &[], ClassAttributes::default());
    }
    name
}

#[test]
fn testNormalizeArrayObjectSubclassWithUntypedNullProperty() {
    let normalizer = normalizer();
    let object = declared::value(&array_object_subclass(), &[]);

    assert_eq!(
        Value::from(php_array!["untypedNull" => Value::Null, "untypedValue" => "hello"]),
        norm(&normalizer, &object, &PhpArray::new()),
    );
}

#[test]
fn testNormalizeWithParentClass() {
    let normalizer = normalizer();
    let group = declared::new(&declared::fixture("Attributes\\GroupDummyChild"), &[]);
    for (setter, value) in [
        ("setBaz", "baz"),
        ("setFoo", "foo"),
        ("setBar", "bar"),
        ("setQuux", "quux"),
        ("setKevin", "Kevin"),
        ("setCoopTilleuls", "coop"),
    ] {
        declared::call(&group, setter, &[value.into()]);
    }
    assert_equals(
        php_array![
            "foo" => "foo",
            "bar" => "bar",
            "quux" => "quux",
            "kevin" => "Kevin",
            "coopTilleuls" => "coop",
            "fooBar" => Value::Null,
            "symfony" => Value::Null,
            "default" => Value::Null,
            "className" => Value::Null,
            "baz" => "baz",
        ],
        &norm(&normalizer, &Value::Object(group), &PhpArray::new()),
    );
}

#[test]
fn testDenormalizeWithParentClass() {
    let normalizer = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo", "bar" => "bar", "kevin" => "Kevin", "baz" => "baz"],
        &declared::fixture("Attributes\\GroupDummyChild"),
        Some("any"),
    );
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &call(&obj, "getBar"));
    assert_equals("Kevin", &call(&obj, "getKevin"));
    assert_equals("baz", &call(&obj, "getBaz"));
    assert_eq!(Value::Null, call(&obj, "getSymfony"));
}

#[test]
fn testConstructorDenormalize() {
    let normalizer = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => "foo", "bar" => "bar"],
        &local("PropertyConstructorDummy"),
        Some("any"),
    );
    assert_equals("foo", &call(&obj, "getFoo"));
    assert_equals("bar", &call(&obj, "getBar"));
}

#[test]
fn testConstructorDenormalizeWithNullArgument() {
    let normalizer = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["foo" => Value::Null, "bar" => "bar"],
        &local("PropertyConstructorDummy"),
        Some("\n            any"),
    );
    assert_eq!(Value::Null, call(&obj, "getFoo"));
    assert_equals("bar", &call(&obj, "getBar"));
}

// --- The feature traits' normalizers ---

fn property(args: PropertyNormalizerArgs) -> Component {
    new_normalizer(args)
}

/// `$normalizer` with `new Serializer([$normalizer])` behind it.
fn with_serializer(normalizer: Component) -> Component {
    serializer(vec![normalizer.clone()]);
    normalizer
}

fn with_class_metadata_factory() -> PropertyNormalizerArgs {
    PropertyNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        ..PropertyNormalizerArgs::default()
    }
}

fn get_normalizer_for_callbacks() -> Component {
    property(PropertyNormalizerArgs::default())
}

fn get_normalizer_for_callbacks_with_property_type_extractor() -> Component {
    property(PropertyNormalizerArgs {
        property_type_extractor: Some(callbacks::get_callback_property_type_extractor()),
        ..PropertyNormalizerArgs::default()
    })
}

fn get_normalizer_for_circular_reference(default_context: PhpArray) -> Component {
    with_serializer(property(PropertyNormalizerArgs {
        default_context,
        ..PropertyNormalizerArgs::default()
    }))
}

fn get_self_referencing_model() -> Value {
    declared::value(&declared::fixture("PropertyCircularReferenceDummy"), &[])
}

fn get_normalizer_for_filter_bool() -> Component {
    property(PropertyNormalizerArgs::default())
}

fn get_denormalizer_for_construct_arguments() -> Component {
    let factory = class_metadata_factory();
    with_serializer(property(PropertyNormalizerArgs {
        class_metadata_factory: Some(factory.clone()),
        name_converter: Some(Arc::new(MetadataAwareNameConverter::new(factory, None))),
        ..PropertyNormalizerArgs::default()
    }))
}

fn get_normalizer_for_groups() -> Component {
    property(with_class_metadata_factory())
}

fn get_denormalizer_for_groups() -> Component {
    property(with_class_metadata_factory())
}

fn get_denormalizer_for_ignored_attributes() -> Component {
    with_serializer(property(PropertyNormalizerArgs::default()))
}

fn get_normalizer_for_ignored_attributes() -> Component {
    with_serializer(property(PropertyNormalizerArgs::default()))
}

fn get_normalizer_for_max_depth() -> Component {
    with_serializer(property(with_class_metadata_factory()))
}

fn get_denormalizer_for_object_to_populate() -> Component {
    with_serializer(property(PropertyNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
        ..PropertyNormalizerArgs::default()
    }))
}

fn get_denormalizer_for_type_enforcement() -> Component {
    let normalizer = property(PropertyNormalizerArgs {
        property_type_extractor: Some(phpdoc_reflection_extractor()),
        ..PropertyNormalizerArgs::default()
    });
    serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        normalizer.clone(),
    ]);
    normalizer
}

fn get_object_collection_with_expected_array() -> (Vec<Value>, Vec<PhpArray>) {
    let typed = features("TypedPropertiesObject");
    let typed_props_object = declared::new(&typed, &[]);
    write(&typed_props_object, "unInitialized", "value2");
    (
        vec![
            declared::value(&typed, &[]),
            Value::Object(typed_props_object),
        ],
        vec![
            php_array!["initialized" => "value", "initialized2" => "value"],
            php_array!["unInitialized" => "value2", "initialized" => "value", "initialized2" => "value"],
        ],
    )
}

fn get_normalizer_for_cacheable_object_attributes_test() -> Component {
    property(PropertyNormalizerArgs::default())
}

fn get_normalizer_for_skip_uninitialized_values() -> Component {
    property(with_class_metadata_factory())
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
fn testRejectInvalidKey() {
    type_enforcement::test_reject_invalid_key(&get_denormalizer_for_type_enforcement());
}

#[test]
fn testDoNotRejectInvalidTypeOnDisableTypeEnforcementContextOption() {
    type_enforcement::test_do_not_reject_invalid_type_on_disable_type_enforcement_context_option(
        &get_denormalizer_for_type_enforcement(),
    );
}

// --- PropertyNormalizerTest's own tests ---

#[test]
fn testSiblingReference() {
    let normalizer = normalizer();
    // `new Serializer([$this->normalizer])` and `setSerializer()`
    let _serializer = serializer(vec![normalizer.clone()]);

    let expected = php_array![
        "sibling0" => php_array!["coopTilleuls" => "Les-Tilleuls.coop"],
        "sibling1" => php_array!["coopTilleuls" => "Les-Tilleuls.coop"],
        "sibling2" => php_array!["coopTilleuls" => "Les-Tilleuls.coop"],
    ];
    assert_equals(
        expected,
        &normalizer
            .normalize(
                &declared::value(&declared::fixture("PropertySiblingHolder"), &[]),
                None,
                &PhpArray::new(),
            )
            .unwrap(),
    );
}

fn with_name_converter(name_converter: Arc<dyn NameConverterInterface>) -> Arc<PropertyNormalizer> {
    let normalizer = new_normalizer(PropertyNormalizerArgs {
        class_metadata_factory: Some(class_metadata_factory()),
        name_converter: Some(name_converter),
        ..PropertyNormalizerArgs::default()
    });
    normalizer.set_serializer(Link::Strong(Arc::new(stubs::SerializerOnly)));
    normalizer
}

#[test]
fn testGroupsNormalizeWithNameConverter() {
    let normalizer =
        with_name_converter(Arc::new(CamelCaseToSnakeCaseNameConverter::new(None, true)));
    let obj = declared::new(&declared::fixture("Attributes\\GroupDummy"), &[]);
    declared::call(&obj, "setFooBar", &["@dunglas".into()]);
    declared::call(&obj, "setSymfony", &["@coopTilleuls".into()]);
    declared::call(&obj, "setCoopTilleuls", &["les-tilleuls.coop".into()]);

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
    let normalizer =
        with_name_converter(Arc::new(CamelCaseToSnakeCaseNameConverter::new(None, true)));
    let obj = declared::new(&declared::fixture("Attributes\\GroupDummy"), &[]);
    declared::call(&obj, "setFooBar", &["@dunglas".into()]);
    declared::call(&obj, "setSymfony", &["@coopTilleuls".into()]);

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
fn testDenormalizeNonExistingAttribute() {
    let normalizer = normalizer();
    assert_equals(
        declared::value(&local("PropertyDummy"), &[]),
        &denorm(
            &normalizer,
            php_array!["non_existing" => true],
            &local("PropertyDummy"),
            None,
        ),
    );
}

#[test]
fn testDenormalizeShouldIgnoreStaticProperty() {
    let normalizer = normalizer();
    let obj = denorm(
        &normalizer,
        php_array!["outOfScope" => true],
        &local("PropertyDummy"),
        None,
    );

    assert_equals(declared::value(&local("PropertyDummy"), &[]), &obj);
    // `PropertyDummy::$outOfScope`: the runtime keeps no static values
    // apart from the declared default, which nothing may have changed.
    let info = php2rs_rustfony_serializer::php::class_info(&local("PropertyDummy")).unwrap();
    let out_of_scope = info.get_property("outOfScope").unwrap();
    assert!(out_of_scope.is_static());
    assert_eq!(
        Some(&Value::from("out_of_scope")),
        out_of_scope.default.as_ref()
    );
}

#[test]
fn testUnableToNormalizeObjectAttribute() {
    let normalizer = normalizer();
    normalizer.set_serializer(Link::Strong(Arc::new(stubs::SerializerOnly)));

    let obj = declared::new(&local("PropertyDummy"), &[]);
    declared::call(&obj, "setBar", &[StdClass::object(PhpArray::new())]);

    expect_error(
        normalizer.normalize(&Value::Object(obj), Some("any"), &PhpArray::new()),
        "LogicException",
        Some(
            "Cannot normalize attribute \"bar\" because the injected serializer is not a normalizer",
        ),
    );
}

#[test]
fn testNoTraversableSupport() {
    let normalizer = normalizer();
    let array_object = Value::new_object(
        php2rs_compatibility_tools::value::object::ArrayObject::new(PhpArray::new()),
    );
    assert!(!supports_normalization(&normalizer, &array_object));
}

#[test]
fn testNoStaticPropertySupport() {
    let normalizer = normalizer();
    assert!(!supports_normalization(
        &normalizer,
        &declared::value(&local("StaticPropertyDummy"), &[]),
    ));
}

#[test]
fn testInheritedPropertiesSupport() {
    let normalizer = normalizer();
    assert!(supports_normalization(
        &normalizer,
        &declared::value(&local("PropertyChildDummy"), &[]),
    ));
}

#[test]
fn testDenormalizeInheritedPrivatePropertyUsesItsType() {
    let normalizer = new_normalizer(PropertyNormalizerArgs {
        property_type_extractor: Some(Arc::new(PropertyInfoExtractor::new(
            vec![],
            vec![Arc::new(ReflectionExtractor::default())],
            vec![],
            vec![],
            vec![],
        ))),
        ..PropertyNormalizerArgs::default()
    });
    let serializer = serializer(vec![
        Arc::new(DateTimeNormalizer::new(
            &php_array![FORMAT_KEY => "Y-m-d H:i:s"],
        )),
        normalizer,
    ]);

    let object = serializer
        .denormalize(
            php_array!["x" => 1, "occurredOn" => "2020-01-02 03:04:05"].into(),
            &local("InheritedPrivatePropertyChild"),
            None,
            &PhpArray::new(),
        )
        .unwrap();

    let occurred_on = call(&object, "occurredOn");
    let occurred_on = occurred_on
        .as_object()
        .unwrap()
        .downcast_ref::<DateTimeImmutable>()
        .expect("a \\DateTimeImmutable");
    assert_eq!("2020-01-02 03:04:05", occurred_on.format("Y-m-d H:i:s"));
}

#[test]
fn testMultiDimensionObject() {
    // Declares the Rust `Dummy` class.
    crate::fixtures::new_dummy();
    let normalizer = get_denormalizer_for_type_enforcement();
    let root = crate::normalizer::support::denormalize(
        &normalizer,
        php_array![
            "children" => php_array![php_array![
                php_array!["foo" => "one", "bar" => "two"],
                php_array!["foo" => "three", "bar" => "four"],
            ]],
            "grandChildren" => php_array![php_array![php_array![
                php_array!["foo" => "five", "bar" => "six"],
                php_array!["foo" => "seven", "bar" => "eight"],
            ]]],
            "intMatrix" => php_array![
                php_array![0, 1, 2],
                php_array![3, 4, 5],
            ],
        ],
        &local("RootDummy"),
        Some("any"),
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(local("RootDummy"), root.as_object().unwrap().class());

    let at = |value: &Value, index: i64| -> Value {
        value
            .as_array()
            .unwrap()
            .get(&Key::Int(index))
            .unwrap()
            .clone()
    };
    let count = |value: &Value| value.as_array().unwrap().len();
    let dummy = declared::fixture("Dummy");

    // children (two dimension array)
    let children = read(&root, "children");
    assert_eq!(1, count(&children));
    assert_eq!(2, count(&at(&children, 0)));
    let first_child = at(&at(&children, 0), 0);
    assert!(first_child.as_object().unwrap().instance_of(&dummy));
    assert_eq!(Value::from("one"), read(&first_child, "foo"));
    assert_eq!(Value::from("two"), read(&first_child, "bar"));

    // grand children (three dimension array)
    let grand_children = read(&root, "grandChildren");
    assert_eq!(1, count(&grand_children));
    assert_eq!(1, count(&at(&grand_children, 0)));
    assert_eq!(2, count(&at(&at(&grand_children, 0), 0)));
    let first_grand_child = at(&at(&at(&grand_children, 0), 0), 0);
    assert!(first_grand_child.as_object().unwrap().instance_of(&dummy));
    assert_eq!(Value::from("five"), read(&first_grand_child, "foo"));
    assert_eq!(Value::from("six"), read(&first_grand_child, "bar"));

    // int matrix
    assert_eq!(
        Value::from(php_array![php_array![0, 1, 2], php_array![3, 4, 5]]),
        read(&root, "intMatrix"),
    );
}

#[test]
fn testNormalizeWithDiscriminator() {
    let normalizer = discriminator_normalizer();
    assert_eq!(
        Value::from(php_array!["type" => "one", "url" => "URL_ONE"]),
        normalizer
            .normalize(
                &declared::value(&local("PropertyDiscriminatedDummyOne"), &[]),
                None,
                &PhpArray::new(),
            )
            .unwrap(),
    );
}

#[test]
fn testDenormalizeWithDiscriminator() {
    let normalizer = discriminator_normalizer();
    let denormalized = declared::new(&local("PropertyDiscriminatedDummyTwo"), &[]);
    write(&denormalized, "url", "url");

    assert_equals(
        Value::Object(denormalized),
        &denorm(
            &normalizer,
            php_array!["type" => "two", "url" => "url"],
            &local("PropertyDummyInterface"),
            None,
        ),
    );
}

#[test]
fn testSupportsAndNormalizeDiscriminatedObjectWithoutProperties() {
    let normalizer = discriminator_normalizer();
    let three = declared::value(&local("PropertyDiscriminatedDummyThree"), &[]);

    assert!(supports_normalization(&normalizer, &three));
    assert_eq!(
        Value::from(php_array!["type" => "three"]),
        normalizer
            .normalize(&three, None, &PhpArray::new())
            .unwrap(),
    );
}

#[test]
fn testSupportsAndDenormalizeDiscriminatedObjectWithoutProperties() {
    let normalizer = discriminator_normalizer();
    let class = local("PropertyDiscriminatedDummyThree");

    assert!(
        normalizer
            .supports_denormalization(
                &php_array!["type" => "three"].into(),
                &class,
                None,
                &PhpArray::new(),
            )
            .unwrap()
    );
    let obj = denorm(&normalizer, php_array!["type" => "three"], &class, None);
    assert!(obj.as_object().unwrap().instance_of(&class));
}

#[test]
fn testDiscriminatorWithAllowExtraAttributesFalse() {
    // Discriminator type property should be allowed with allow_extra_attributes=false
    let normalizer = discriminator_normalizer();

    let obj = normalizer
        .denormalize(
            php_array!["type" => "one"].into(),
            &local("PropertyDummyInterface"),
            None,
            &php_array!["allow_extra_attributes" => false],
        )
        .unwrap();

    assert!(
        obj.as_object()
            .unwrap()
            .instance_of(&local("PropertyDiscriminatedDummyOne"))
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
            &local("PropertyNestedDiscriminatorBase"),
            None,
            &php_array!["allow_extra_attributes" => false],
        )
        .unwrap();

    assert!(
        obj.as_object()
            .unwrap()
            .instance_of(&local("PropertyNestedDiscriminatorSubSub"))
    );
    assert_eq!(Value::from("FOO"), read(&obj, "foo"));
    assert_eq!(Value::from("BAR"), read(&obj, "bar"));
    assert_eq!(Value::from("BAZ"), read(&obj, "baz"));
}

fn typed_serializer() -> Arc<php2rs_rustfony_serializer::Serializer> {
    serializer(vec![property(PropertyNormalizerArgs {
        property_type_extractor: Some(phpdoc_reflection_extractor()),
        ..PropertyNormalizerArgs::default()
    })])
}

#[rstest]
#[case::readonly_typed_property("PropertyReadonlyTypedDummy")]
#[case::plain_typed_property("PropertyTypedDummy")]
fn testTypeMismatchOnTypedPropertyIsCollectedAsDenormalizationError(#[case] class: &str) {
    let serializer = typed_serializer();

    let error = serializer
        .denormalize(
            php_array!["name" => php_array!["oops"]].into(),
            &local(class),
            None,
            &php_array![
                COLLECT_DENORMALIZATION_ERRORS => true,
                DISABLE_TYPE_ENFORCEMENT => true,
            ],
        )
        .expect_err("Expected a \"PartialDenormalizationException\".");
    let partial = error.partial().expect("a PartialDenormalizationException");

    assert_eq!(1, partial.not_normalizable_errors.len());
    let error: &Error = &partial.not_normalizable_errors[0];
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException"));
    assert_eq!(Some("name"), error.get_path());
    let details = error.not_normalizable_value().unwrap();
    assert_eq!(Some("array"), details.current_type.as_deref());
    assert_eq!(
        Some(vec!["unknown".to_owned()]),
        details.expected_types.clone()
    );
    assert!(error.get_previous().unwrap().is_a("TypeError"));
}

#[test]
fn testTypeMismatchOnTypedPropertyIsRethrownAsNotNormalizableValueException() {
    let serializer = typed_serializer();

    let error = expect_error(
        serializer.denormalize(
            php_array!["name" => php_array!["oops"]].into(),
            &local("PropertyTypedDummy"),
            None,
            &php_array![DISABLE_TYPE_ENFORCEMENT => true],
        ),
        "NotNormalizableValueException",
        None,
    );
    assert_eq!(Some("name"), error.get_path());
    assert!(error.get_previous().unwrap().is_a("TypeError"));
}
