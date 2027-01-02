//! Port of Symfony\Bridge\Doctrine\Tests\Form\ChoiceList\ORMQueryBuilderLoaderTest.
//!
//! The mocked builder is in `orm_query_builder_loader_mock.rs`;
//! `testFilterUid` and `testUidThrowProperException` need the bridge's uid
//! DBAL types, so they are in `orm_query_builder_loader_uid_test.rs` (the
//! `uid` test binary).
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/ChoiceList/ORMQueryBuilderLoaderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_doctrine_bridge::form::choice_list::EntityLoaderInterface;
use php2rust_doctrine_dbal::{ArrayParameterType, DriverManager};
use php2rust_doctrine_event_manager::EventManager;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use rstest::rstest;

use super::orm_query_builder_loader_mock::{check, check_on, loader_of};
use crate::doctrine_test_helper::{FIXTURES, create_test_configuration};

/// `checkIdentifierType($classname, $expectedType)`.
fn check_identifier_type(classname: &str, expected_type: ArrayParameterType) {
    check(
        &format!("{FIXTURES}{classname}"),
        "id",
        php_array![1, 2],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id".to_owned(),
            php_array![1, 2],
            expected_type,
        ),
    );
}

#[test]
fn testIdentifierTypeIsStringArray() {
    check_identifier_type("SingleStringIdEntity", ArrayParameterType::String);
}

#[test]
fn testIdentifierTypeIsIntegerArray() {
    check_identifier_type("SingleIntIdEntity", ArrayParameterType::Integer);
}

#[test]
fn testFilterNonIntegerValues() {
    check(
        &format!("{FIXTURES}SingleIntIdEntity"),
        "id",
        php_array![1, "", 2, 3, "foo", "9223372036854775808"],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id".to_owned(),
            php_array![1, 2, 3, "9223372036854775808"],
            ArrayParameterType::Integer,
        ),
    );
}

#[rstest]
#[case::GuidIdEntity("GuidIdEntity")]
#[case::UuidIdEntity("UuidIdEntity")]
fn testFilterEmptyUuids(#[case] entity_class: &str) {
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
            php_array![
                "71c5fd46-3f16-4abb-bad7-90ac1e654a2d",
                "b98e8e11-2897-44df-ad24-d2627eb7f499"
            ],
            ArrayParameterType::String,
        ),
    );
}

#[test]
fn testEmbeddedIdentifierName() {
    check(
        &format!("{FIXTURES}EmbeddedIdentifierEntity"),
        "id.value",
        php_array![1, "", 2, 3, "foo"],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id_value".to_owned(),
            php_array![1, 2, 3],
            ArrayParameterType::Integer,
        ),
    );
}

/// `createEntityManagerWithPlatform(new PostgreSQLPlatform())`: the
/// version of the server is given, so nothing connects to it.
fn create_postgresql_entity_manager() -> Arc<EntityManager> {
    let config = create_test_configuration();
    let params = php_array!["driver" => "pdo_pgsql", "serverVersion" => "16"];
    let connection = Arc::new(DriverManager::get_connection(params, None).unwrap());
    EntityManager::create(connection, config, Some(Arc::new(EventManager::new()))).unwrap()
}

#[test]
fn testFilterOutOfRangeIntegersOnPostgreSql() {
    check_on(
        create_postgresql_entity_manager(),
        &format!("{FIXTURES}SingleIntIdEntity"),
        "id",
        &php_array![
            1,
            "0",
            "-5",
            "2147483647",
            "-2147483648",
            "-2147483649",
            "2147483648",
            "4397945181",
            "-4397945181",
            "9223372036854775808"
        ],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id".to_owned(),
            php_array![1, "0", "-5", "2147483647", "-2147483648"],
            ArrayParameterType::Integer,
        ),
    );
}

#[test]
fn testReturnEmptyWhenAllIntegersAreOutOfRangeOnPostgreSql() {
    let em = create_postgresql_entity_manager();
    let (loader, calls) = loader_of(em, &format!("{FIXTURES}SingleIntIdEntity"));

    let entities = loader
        .get_entities_by_ids("id", &php_array!["4397945181"])
        .unwrap();

    assert_eq!(PhpArray::new(), entities);
    assert_eq!(0, calls.lock().unwrap().get_query);
}

#[rstest]
#[case::GuidIdEntity("GuidIdEntity")]
#[case::UuidIdEntity("UuidIdEntity")]
fn testFilterInvalidGuidsOnNativeGuidPlatform(#[case] entity_class: &str) {
    check_on(
        create_postgresql_entity_manager(),
        &format!("{FIXTURES}{entity_class}"),
        "id",
        &php_array![
            "71c5fd46-3f16-4abb-bad7-90ac1e654a2d",
            "B98E8E11-2897-44DF-AD24-D2627EB7F499",
            "foo",
            1,
            "71c5fd463f164abbbad790ac1e654a2d",
            "{4d0a0dcb-2ba2-4b30-b4b5-2b3e26b45ae7}",
            "{4d0a0dcb-2ba2-4b30-b4b5-2b3e26b45ae7",
            "71c5fd46-3f16-4abb-bad7-90ac1e654a2d\n"
        ],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id".to_owned(),
            php_array![
                "71c5fd46-3f16-4abb-bad7-90ac1e654a2d",
                "B98E8E11-2897-44DF-AD24-D2627EB7F499"
            ],
            ArrayParameterType::String,
        ),
    );
}

#[test]
fn testReturnEmptyWhenAllGuidsInvalidOnNativeGuidPlatform() {
    let em = create_postgresql_entity_manager();
    let (loader, calls) = loader_of(em, &format!("{FIXTURES}GuidIdEntity"));

    let entities = loader
        .get_entities_by_ids("id", &php_array!["foo", "123"])
        .unwrap();

    assert_eq!(PhpArray::new(), entities);
    assert_eq!(0, calls.lock().unwrap().get_query);
}

#[rstest]
#[case::GuidIdEntity("GuidIdEntity")]
#[case::UuidIdEntity("UuidIdEntity")]
fn testDoesNotFilterNonGuidValuesOnSqlite(#[case] entity_class: &str) {
    check(
        &format!("{FIXTURES}{entity_class}"),
        "id",
        php_array!["71c5fd46-3f16-4abb-bad7-90ac1e654a2d", "", "foo", 1],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id".to_owned(),
            php_array!["71c5fd46-3f16-4abb-bad7-90ac1e654a2d", "foo", 1],
            ArrayParameterType::String,
        ),
    );
}
