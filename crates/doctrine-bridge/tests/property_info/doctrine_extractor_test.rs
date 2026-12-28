//! Port of `DoctrineExtractorTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/PropertyInfo/DoctrineExtractorTest.php

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_doctrine_bridge::property_info::DoctrineExtractor;
use php2rs_rustfony_doctrine_bridge::test::recorded_classes;
use php2rust_doctrine_dbal::DriverManager;
use php2rust_doctrine_dbal::types::{TypeArgument, add_type, has_type};
use php2rust_doctrine_event_manager::EventManager;
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::mapping::driver::AttributeDriver;
use php2rust_doctrine_orm::run_now::run_now;
use rstest::rstest;
use symfony_property_info::{
    Context, PropertyAccessExtractor, PropertyListExtractor, PropertyTypeExtractor,
};
use symfony_type_info::{IsList, Type, TypeIdentifier, class_table};

use super::doctrine_foo_type::DoctrineFooType;
use crate::register_uid_types;

/// The fixtures' namespace.
const FIXTURES: &str = "Symfony\\Bridge\\Doctrine\\Tests\\PropertyInfo\\Fixtures\\";

/// `Doctrine\Common\Collections\Collection`.
const COLLECTION: &str = "Doctrine\\Common\\Collections\\Collection";

fn fixture(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

/// Declares the recorded fixtures (`tests/data/property_info_fixtures.json`)
/// and registers `foo`, `uuid` and `ulid` (`DoctrineTestHelper::registerTypes()`).
fn declare_fixtures() {
    static ONCE: Once = Once::new();
    register_uid_types();
    ONCE.call_once(|| {
        recorded_classes::declare(include_str!("../data/property_info_fixtures.json")).unwrap();
        // The enums as type-info's reflection sees them.
        class_table::declare_enum(&fixture("EnumString"), Some(TypeIdentifier::String), &[]);
        class_table::declare_enum(&fixture("EnumInt"), Some(TypeIdentifier::Int), &[]);
        if !has_type("foo") {
            add_type("foo", TypeArgument::Instance(Arc::new(DoctrineFooType))).unwrap();
        }
    });
}

/// `createExtractor()`.
fn create_extractor() -> DoctrineExtractor {
    declare_fixtures();
    let config = Configuration::new();
    config.set_metadata_driver_impl(Arc::new(
        AttributeDriver::new(Vec::<String>::new(), true).unwrap(),
    ));
    config.enable_native_lazy_objects(true).unwrap();

    let mut params = PhpArray::new();
    params.insert("driver", Value::string("pdo_sqlite"));
    let connection = Arc::new(DriverManager::get_connection(params, None).unwrap());
    let entity_manager = EntityManager::create(
        Arc::clone(&connection),
        config,
        Some(Arc::new(EventManager::new())),
    )
    .unwrap();
    run_now(async {
        let platform = connection.get_database_platform().await.unwrap();
        platform
            .register_doctrine_type_mapping_dyn("custom_foo", "foo")
            .unwrap();
        Ok(())
    })
    .unwrap();

    DoctrineExtractor::new(entity_manager)
}

fn get_type(class: &str, property: &str) -> Option<Type> {
    create_extractor()
        .get_type(class, property, &Context::default())
        .unwrap()
}

fn collection_of_relations(key: Option<Type>) -> Type {
    Type::collection(
        Type::object_of(COLLECTION),
        Some(Type::object_of(&fixture("DoctrineRelation"))),
        key,
        IsList::No,
    )
    .unwrap()
}

#[rstest]
fn testGetProperties() {
    let expected: Vec<String> = [
        // Fields
        "id",
        "guid",
        "uuid",
        "ulid",
        "time",
        "timeImmutable",
        "dateInterval",
        "simpleArray",
        "float",
        "decimal",
        "bool",
        "binary",
        "customFoo",
        "bigint",
        "json",
        // Associations
        "foo",
        "bar",
        "indexedRguid",
        "indexedBar",
        "indexedFoo",
        "indexedBaz",
        "indexedByDt",
        "indexedByCustomType",
        "indexedByUuid",
        "indexedBuz",
        "dummyGeneratedValueList",
    ]
    .map(str::to_owned)
    .to_vec();
    assert_eq!(
        create_extractor()
            .get_properties(&fixture("DoctrineDummy"), &Context::default())
            .unwrap(),
        Some(expected)
    );
}

#[rstest]
fn testTestGetPropertiesWithEmbedded() {
    assert_eq!(
        create_extractor()
            .get_properties(&fixture("DoctrineWithEmbedded"), &Context::default())
            .unwrap(),
        Some(vec!["id".to_owned(), "embedded".to_owned()])
    );
}

#[rstest]
fn testGetPropertiesCatchException() {
    assert_eq!(
        create_extractor()
            .get_properties("Not\\Exist", &Context::default())
            .unwrap(),
        None
    );
}

#[rstest]
fn testGeneratedValueNotWritable() {
    let extractor = create_extractor();
    let class = fixture("DoctrineGeneratedValue");
    let context = Context::default();
    assert_eq!(
        (
            extractor.is_writable(&class, "id", &context).unwrap(),
            extractor.is_readable(&class, "id", &context).unwrap(),
            extractor.is_writable(&class, "foo", &context).unwrap(),
            extractor.is_readable(&class, "foo", &context).unwrap(),
        ),
        (Some(false), None, None, None)
    );
}

#[rstest]
fn testExtractWithEmbedded() {
    assert_eq!(
        get_type(&fixture("DoctrineWithEmbedded"), "embedded"),
        Some(Type::object_of(&fixture("DoctrineEmbeddable")))
    );
}

#[rstest]
#[case::enum_string("enumString", Some(Type::enum_of(&fixture("EnumString"), None).unwrap()))]
#[case::enum_int("enumInt", Some(Type::enum_of(&fixture("EnumInt"), None).unwrap()))]
#[case::enum_string_array("enumStringArray", None)]
#[case::enum_int_array(
    "enumIntArray",
    Some(Type::list(Some(Type::enum_of(&fixture("EnumInt"), None).unwrap())).unwrap())
)]
#[case::enum_custom("enumCustom", None)]
fn testExtractEnum(#[case] property: &str, #[case] expected: Option<Type>) {
    declare_fixtures();
    assert_eq!(get_type(&fixture("DoctrineEnum"), property), expected);
}

#[rstest]
#[case::id("id", Some(Type::int()))]
#[case::guid("guid", Some(Type::string()))]
#[case::uuid("uuid", None)]
#[case::ulid("ulid", None)]
#[case::bigint("bigint", Some(Type::union(vec![Type::int(), Type::string()]).unwrap()))]
#[case::time("time", Some(Type::object_of("DateTime")))]
#[case::time_immutable("timeImmutable", Some(Type::object_of("DateTimeImmutable")))]
#[case::date_interval("dateInterval", Some(Type::object_of("DateInterval")))]
#[case::float("float", Some(Type::float()))]
#[case::decimal("decimal", Some(Type::string()))]
#[case::bool("bool", Some(Type::bool()))]
#[case::binary("binary", Some(Type::resource()))]
#[case::foo(
    "foo",
    Some(Type::nullable(Type::object_of(&fixture("DoctrineRelation"))).unwrap())
)]
#[case::bar("bar", Some(collection_of_relations(Some(Type::int()))))]
#[case::indexed_rguid("indexedRguid", Some(collection_of_relations(Some(Type::string()))))]
#[case::indexed_bar("indexedBar", Some(collection_of_relations(Some(Type::string()))))]
#[case::indexed_foo("indexedFoo", Some(collection_of_relations(Some(Type::string()))))]
#[case::indexed_baz("indexedBaz", Some(collection_of_relations(Some(Type::int()))))]
#[case::simple_array("simpleArray", Some(Type::list(Some(Type::string())).unwrap()))]
#[case::custom_foo("customFoo", None)]
#[case::not_mapped("notMapped", None)]
#[case::indexed_by_dt("indexedByDt", Some(collection_of_relations(None)))]
#[case::indexed_by_custom_type("indexedByCustomType", Some(collection_of_relations(None)))]
#[case::indexed_by_uuid("indexedByUuid", Some(collection_of_relations(None)))]
#[case::indexed_buz("indexedBuz", Some(collection_of_relations(Some(Type::string()))))]
#[case::dummy_generated_value_list(
    "dummyGeneratedValueList",
    Some(collection_of_relations(Some(Type::int())))
)]
#[case::json("json", None)]
fn testExtract(#[case] property: &str, #[case] expected: Option<Type>) {
    declare_fixtures();
    assert_eq!(get_type(&fixture("DoctrineDummy"), property), expected);
}

#[rstest]
fn testGetTypeCatchException() {
    assert_eq!(get_type("Not\\Exist", "baz"), None);
}
