//! Port of Symfony\Bridge\Doctrine\Tests\Form\ChoiceList\ORMQueryBuilderLoaderTest,
//! uid tests: ids of the bridge's uid DBAL types (`UuidType`, `UlidType`
//! and the test's `CustomUuidIdType`, see `tests/uid_main.rs`).
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/ChoiceList/ORMQueryBuilderLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::form::choice_list::EntityLoaderInterface;
use php2rust_doctrine_dbal::types::{GuidType, TypeArgument, TypeRegistry};
use php2rust_doctrine_dbal::{ArrayParameterType, Configuration, DriverManager};
use php2rust_doctrine_event_manager::EventManager;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use rstest::rstest;
use symfony_uid::{AbstractUid, Uuid};

use crate::doctrine_test_helper::{
    FIXTURES, create_test_configuration, create_test_entity_manager,
};
use crate::orm_query_builder_loader_mock::{check, loader_of};
use crate::register_uid_types;

/// `Uuid::fromString($uuid)->toBinary()`.
fn binary(uuid: &str) -> Value {
    Value::string(Uuid::from_string(uuid.as_bytes()).unwrap().to_binary())
}

#[rstest]
#[case::UuidIdEntity("UuidIdEntity")]
#[case::UlidIdEntity("UlidIdEntity")]
#[case::CustomUuidIdEntity("CustomUuidIdEntity")]
fn testFilterUid(#[case] entity_class: &str) {
    register_uid_types();
    check(
        &format!("{FIXTURES}{entity_class}"),
        "id",
        php_array![
            "71c5fd46-3f16-4abb-bad7-90ac1e654a2d",
            "",
            "b98e8e11-2897-44df-ad24-d2627eb7f499"
        ],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id".to_owned(),
            PhpArray::list([
                binary("71c5fd46-3f16-4abb-bad7-90ac1e654a2d"),
                binary("b98e8e11-2897-44df-ad24-d2627eb7f499"),
            ]),
            ArrayParameterType::String,
        ),
    );
}

#[rstest]
#[case::UuidIdEntity("UuidIdEntity", "uuid")]
#[case::UlidIdEntity("UlidIdEntity", "ulid")]
#[case::CustomUuidIdEntity(
    "CustomUuidIdEntity",
    "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\CustomUuidIdType"
)]
fn testUidThrowProperException(#[case] entity_class: &str, #[case] type_name: &str) {
    register_uid_types();
    let (loader, calls) = loader_of(
        create_test_entity_manager(None),
        &format!("{FIXTURES}{entity_class}"),
    );
    let error = loader
        .get_entities_by_ids("id", &php_array!["hello"])
        .expect_err("a TransformationFailedException");
    assert_eq!(
        (
            true,
            format!("Failed to transform \"hello\" into \"{type_name}\"."),
            0,
        ),
        (
            error.is_a("Symfony\\Component\\Form\\Exception\\TransformationFailedException"),
            error.message,
            calls.lock().unwrap().get_query,
        )
    );
}

/// Not upstream's: the types come from the type provider of the connection,
/// here one whose `uuid` type keeps the strings.
#[test]
fn reads_the_types_of_the_connection() {
    register_uid_types();
    let types = [(
        "uuid".to_owned(),
        TypeArgument::Instance(Arc::new(GuidType)),
    )];
    let mut config = Configuration::new();
    config.set_type_provider(Arc::new(TypeRegistry::with_types(types).unwrap()));
    let connection = DriverManager::get_connection(
        php_array!["driver" => "pdo_sqlite", "memory" => true],
        Some(config),
    )
    .unwrap();
    let em = EntityManager::create(
        Arc::new(connection),
        create_test_configuration(),
        Some(Arc::new(EventManager::new())),
    )
    .unwrap();
    let ids = php_array!["71c5fd46-3f16-4abb-bad7-90ac1e654a2d"];

    let (loader, calls) = loader_of(em, &format!("{FIXTURES}UuidIdEntity"));
    loader.get_entities_by_ids("id", &ids).unwrap();

    assert_eq!(ids, calls.lock().unwrap().set_parameter[0].1);
}
