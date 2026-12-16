//! Port of Symfony\Bridge\Doctrine\Tests\Form\ChoiceList\ORMQueryBuilderLoaderTest,
//! uid tests: ids of the bridge's uid DBAL types (`UuidType`, `UlidType`
//! and the test's `CustomUuidIdType`, see `tests/uid_main.rs`).
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/ChoiceList/ORMQueryBuilderLoaderTest.php

use php_value::{PhpArray, Value, php_array};
use php2rust_doctrine_dbal::ArrayParameterType;
use rstest::rstest;
use symfony_doctrine_bridge::form::choice_list::EntityLoaderInterface;
use symfony_uid::{AbstractUid, Uuid};

use crate::doctrine_test_helper::FIXTURES;
use crate::orm_query_builder_loader_mock::{check, loader};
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
    let (loader, calls) = loader(&format!("{FIXTURES}{entity_class}"));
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
