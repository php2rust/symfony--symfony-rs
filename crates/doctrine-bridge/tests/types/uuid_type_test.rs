//! `UuidTypeTest`.
//!
//! Upstream: symfony/doctrine-bridge Tests/Types/UuidTypeTest.php

use std::sync::Arc;

use php_value::object::StdClass;
use php_value::{PhpArray, Value, php_array};
use php2rust_doctrine_dbal::platforms::{
    AbstractPlatform, MariaDBPlatform, MySQLPlatform, PostgreSQLPlatform, SQLitePlatform,
};
use php2rust_doctrine_dbal::types::Type;
use rstest::rstest;
use symfony_doctrine_bridge::types::uuid_type::UuidType;
use symfony_uid::Uuid;
use symfony_uid::value::{Uid, UidValue};

use super::{AbstractUidMock, assert_conversion_exception};

const DUMMY_UUID: &str = "9f755235-5a2d-4aba-9605-e9962b312e50";

/// `Uuid::fromString(self::DUMMY_UUID)`.
fn dummy_uuid() -> Value {
    UidValue::value(Uid::Uuid(
        Uuid::from_string(DUMMY_UUID.as_bytes()).expect("a UUID"),
    ))
}

#[test]
fn testUuidConvertsToDatabaseValue() {
    let uuid = dummy_uuid();

    let expected = uuid.to_php_string_or_stringable().expect("__toString()");
    let actual = UuidType
        .convert_to_database_value(&uuid, &PostgreSQLPlatform::new())
        .expect("convertToDatabaseValue()");

    assert_eq!(actual, Value::String(expected));
}

#[test]
fn testUuidInterfaceConvertsToNativeUidDatabaseValue() {
    let mock = Arc::new(AbstractUidMock::new("toRfc4122"));
    let uuid = Value::Object(mock.clone());

    let actual = UuidType
        .convert_to_database_value(&uuid, &PostgreSQLPlatform::new())
        .expect("convertToDatabaseValue()");

    assert_eq!(actual, Value::from("foo"));
    assert_eq!(mock.calls(), 1);
}

#[test]
fn testUuidInterfaceConvertsToBinaryDatabaseValue() {
    let mock = Arc::new(AbstractUidMock::new("toBinary"));
    let uuid = Value::Object(mock.clone());

    let actual = UuidType
        .convert_to_database_value(&uuid, &MySQLPlatform::new())
        .expect("convertToDatabaseValue()");

    assert_eq!(actual, Value::from("foo"));
    assert_eq!(mock.calls(), 1);
}

#[test]
fn testUuidStringConvertsToDatabaseValue() {
    let actual = UuidType
        .convert_to_database_value(&Value::from(DUMMY_UUID), &PostgreSQLPlatform::new())
        .expect("convertToDatabaseValue()");

    assert_eq!(actual, Value::from(DUMMY_UUID));
}

#[test]
fn testNotSupportedTypeConversionForDatabaseValue() {
    assert_conversion_exception(
        UuidType
            .convert_to_database_value(&StdClass::object(PhpArray::new()), &SQLitePlatform::new()),
    );
}

#[test]
fn testNullConversionForDatabaseValue() {
    assert_eq!(
        UuidType
            .convert_to_database_value(&Value::Null, &SQLitePlatform::new())
            .expect("convertToDatabaseValue()"),
        Value::Null
    );
}

#[test]
fn testUuidInterfaceConvertsToPHPValue() {
    let uuid = Value::Object(Arc::new(AbstractUidMock::new("toRfc4122")));
    let actual = UuidType
        .convert_to_php_value(&uuid, &SQLitePlatform::new())
        .expect("convertToPHPValue()");

    assert!(actual.identical(&uuid));
}

#[test]
fn testUuidConvertsToPHPValue() {
    let uuid = UuidType
        .convert_to_php_value(&Value::from(DUMMY_UUID), &SQLitePlatform::new())
        .expect("convertToPHPValue()");

    assert!(
        uuid.as_object()
            .expect("an object")
            .instance_of("Symfony\\Component\\Uid\\Uuid")
    );
    assert_eq!(
        uuid.to_php_string_or_stringable()
            .expect("__toString()")
            .to_string_lossy(),
        DUMMY_UUID
    );
}

#[test]
fn testInvalidUuidConversionForPHPValue() {
    assert_conversion_exception(
        UuidType.convert_to_php_value(&Value::from("abcdefg"), &SQLitePlatform::new()),
    );
}

#[test]
fn testNullConversionForPHPValue() {
    assert_eq!(
        UuidType
            .convert_to_php_value(&Value::Null, &SQLitePlatform::new())
            .expect("convertToPHPValue()"),
        Value::Null
    );
}

#[test]
fn testReturnValueIfUuidForPHPValue() {
    let uuid = UidValue::value(Uid::Uuid(Uuid::v4()));

    let actual = UuidType
        .convert_to_php_value(&uuid, &SQLitePlatform::new())
        .expect("convertToPHPValue()");
    assert!(actual.identical(&uuid));
}

#[test]
fn testGetName() {
    assert_eq!(UuidType.get_name(), "uuid");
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
    let declaration = UuidType
        .get_sql_declaration(&php_array! { "length" => 36 }, platform.as_ref())
        .expect("getSqlDeclaration()");
    assert_eq!(declaration.to_string_lossy(), expected_declaration);
}

#[test]
fn testRequiresSQLCommentHint() {
    assert!(UuidType.requires_sql_comment_hint());
}
