//! `UlidTypeTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Types/UlidTypeTest.php

use std::sync::Arc;

use php_value::object::StdClass;
use php_value::{PhpArray, Value, php_array};
use php2rust_doctrine_dbal::platforms::{
    AbstractPlatform, MariaDBPlatform, MySQLPlatform, PostgreSQLPlatform, SQLitePlatform,
};
use php2rust_doctrine_dbal::types::Type;
use rstest::rstest;
use symfony_doctrine_bridge::types::ulid_type::UlidType;
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Ulid};

use super::{AbstractUidMock, assert_conversion_exception};

const DUMMY_ULID: &str = "01EEDQEK6ZAZE93J8KG5B4MBJC";

/// `Ulid::fromString(self::DUMMY_ULID)`.
fn dummy_ulid() -> Ulid {
    Ulid::from_string(DUMMY_ULID.as_bytes()).expect("a ULID")
}

#[test]
fn testUlidConvertsToDatabaseValue() {
    let ulid = dummy_ulid();

    let expected = ulid.to_rfc4122();
    let actual = UlidType
        .convert_to_database_value(
            &UidValue::value(Uid::Ulid(ulid)),
            &PostgreSQLPlatform::new(),
        )
        .expect("convertToDatabaseValue()");

    assert_eq!(actual, Value::from(expected));
}

#[test]
fn testUlidInterfaceConvertsToDatabaseValue() {
    let mock = Arc::new(AbstractUidMock::new("toRfc4122"));
    let ulid = Value::Object(mock.clone());

    let actual = UlidType
        .convert_to_database_value(&ulid, &PostgreSQLPlatform::new())
        .expect("convertToDatabaseValue()");

    assert_eq!(actual, Value::from("foo"));
    assert_eq!(mock.calls(), 1);
}

#[test]
fn testUlidStringConvertsToDatabaseValue() {
    let actual = UlidType
        .convert_to_database_value(&Value::from(DUMMY_ULID), &PostgreSQLPlatform::new())
        .expect("convertToDatabaseValue()");

    let expected = dummy_ulid().to_rfc4122();

    assert_eq!(actual, Value::from(expected));
}

#[test]
fn testNotSupportedTypeConversionForDatabaseValue() {
    assert_conversion_exception(
        UlidType
            .convert_to_database_value(&StdClass::object(PhpArray::new()), &SQLitePlatform::new()),
    );
}

#[test]
fn testNullConversionForDatabaseValue() {
    assert_eq!(
        UlidType
            .convert_to_database_value(&Value::Null, &SQLitePlatform::new())
            .expect("convertToDatabaseValue()"),
        Value::Null
    );
}

#[test]
fn testUlidInterfaceConvertsToPHPValue() {
    let ulid = Value::Object(Arc::new(AbstractUidMock::new("toRfc4122")));
    let actual = UlidType
        .convert_to_php_value(&ulid, &SQLitePlatform::new())
        .expect("convertToPHPValue()");

    assert!(actual.identical(&ulid));
}

#[test]
fn testUlidConvertsToPHPValue() {
    let ulid = UlidType
        .convert_to_php_value(&Value::from(DUMMY_ULID), &SQLitePlatform::new())
        .expect("convertToPHPValue()");

    assert!(
        ulid.as_object()
            .expect("an object")
            .instance_of("Symfony\\Component\\Uid\\Ulid")
    );
    assert_eq!(
        ulid.to_php_string_or_stringable()
            .expect("__toString()")
            .to_string_lossy(),
        DUMMY_ULID
    );
}

#[test]
fn testInvalidUlidConversionForPHPValue() {
    assert_conversion_exception(
        UlidType.convert_to_php_value(&Value::from("abcdefg"), &SQLitePlatform::new()),
    );
}

#[test]
fn testNullConversionForPHPValue() {
    assert_eq!(
        UlidType
            .convert_to_php_value(&Value::Null, &SQLitePlatform::new())
            .expect("convertToPHPValue()"),
        Value::Null
    );
}

#[test]
fn testReturnValueIfUlidForPHPValue() {
    let ulid = UidValue::value(Uid::Ulid(Ulid::new(None).expect("new Ulid()")));

    let actual = UlidType
        .convert_to_php_value(&ulid, &SQLitePlatform::new())
        .expect("convertToPHPValue()");
    assert!(actual.identical(&ulid));
}

#[test]
fn testGetName() {
    assert_eq!(UlidType.get_name(), "ulid");
}

#[rstest]
#[case::postgresql(Box::new(PostgreSQLPlatform::new()), "UUID")]
#[case::sqlite(Box::new(SQLitePlatform::new()), "BLOB")]
#[case::mysql(Box::new(MySQLPlatform::new()), "BINARY(16)")]
#[case::mariadb(Box::new(MariaDBPlatform::new()), "BINARY(16)")]
fn testGetGuidTypeDeclarationSQL(
    #[case] platform: Box<dyn AbstractPlatform>,
    #[case] expected_declaration: &str,
) {
    let declaration = UlidType
        .get_sql_declaration(&php_array! { "length" => 36 }, platform.as_ref())
        .expect("getSqlDeclaration()");
    assert_eq!(declaration.to_string_lossy(), expected_declaration);
}

#[test]
fn testRequiresSQLCommentHint() {
    assert!(UlidType.requires_sql_comment_hint());
}
