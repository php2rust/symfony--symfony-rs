//! Port of Symfony\Bridge\Doctrine\Tests\Form\ChoiceList\ORMQueryBuilderLoaderTest.
//!
//! The mocked builder is in `orm_query_builder_loader_mock.rs`;
//! `testFilterUid` and `testUidThrowProperException` need the bridge's uid
//! DBAL types, so they are in `orm_query_builder_loader_uid_test.rs` (the
//! `uid` test binary).
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/ChoiceList/ORMQueryBuilderLoaderTest.php

use php_value::php_array;
use php2rust_doctrine_dbal::ArrayParameterType;
use rstest::rstest;

use super::orm_query_builder_loader_mock::check;
use crate::doctrine_test_helper::FIXTURES;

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
