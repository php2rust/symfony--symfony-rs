//! Port of Symfony\Bridge\Doctrine\Tests\Types\UuidTypeTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/Types/UuidTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::types::UidDbalType;
use php2rs_rustfony_doctrine_bridge::types::uuid_type::uuid_type;
use php2rust_doctrine_dbal::platforms::{
    AbstractPlatform, MariaDBPlatform, MySQLPlatform, PostgreSQLPlatform, SQLitePlatform,
};
use php2rust_doctrine_dbal::types::{ConversionError, Type};
use rstest::{fixture, rstest};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Uuid};

use super::mock_uid::MockUid;

const DUMMY_UUID: &str = "9f755235-5a2d-4aba-9605-e9962b312e50";

#[fixture]
fn r#type() -> UidDbalType {
    uuid_type()
}

/// `Uuid::fromString($uuid)` as a value.
fn uuid(text: &str) -> Value {
    UidValue::value(Uid::Uuid(Uuid::from_string(text.as_bytes()).unwrap()))
}

/// `assertEquals($expected, $actual)` on strings.
#[track_caller]
fn assert_equals(expected: &Value, actual: &Value) {
    assert!(
        loose_equals(expected, actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `(string) $value`.
fn string(value: &Value) -> Value {
    Value::String(value.to_php_string_or_stringable().unwrap())
}

#[rstest]
fn testUuidConvertsToDatabaseValue(r#type: UidDbalType) {
    let uuid = uuid(DUMMY_UUID);
    let expected = string(&uuid);
    let actual = r#type
        .convert_to_database_value(&uuid, &PostgreSQLPlatform::new())
        .unwrap();
    assert_equals(&expected, &actual);
}

/// A mocked uid whose `$method()` returns `text`, converted on
/// `platform`: `text`, from one call.
fn mock_converts(
    r#type: &UidDbalType,
    method: &'static str,
    text: &[u8],
    platform: &dyn AbstractPlatform,
) {
    let mock = Arc::new(MockUid {
        method,
        text: text.to_vec(),
        ..MockUid::default()
    });
    let actual = r#type
        .convert_to_database_value(&Value::Object(mock.clone()), platform)
        .unwrap();
    assert_eq!(1, mock.calls());
    assert_equals(&Value::string(text.to_vec()), &actual);
}

#[rstest]
fn testUuidInterfaceConvertsToNativeUidDatabaseValue(r#type: UidDbalType) {
    mock_converts(
        &r#type,
        "toRfc4122",
        DUMMY_UUID.as_bytes(),
        &PostgreSQLPlatform::new(),
    );
}

#[rstest]
fn testUuidInterfaceConvertsToBinaryDatabaseValue(r#type: UidDbalType) {
    let binary = Uuid::from_string(DUMMY_UUID.as_bytes())
        .unwrap()
        .to_binary();
    mock_converts(&r#type, "toBinary", &binary, &MySQLPlatform::new());
}

#[rstest]
fn testUuidStringConvertsToDatabaseValue(r#type: UidDbalType) {
    let actual = r#type
        .convert_to_database_value(&Value::from(DUMMY_UUID), &PostgreSQLPlatform::new())
        .unwrap();
    assert_equals(&Value::from(DUMMY_UUID), &actual);
}

#[rstest]
fn testNotSupportedTypeConversionForDatabaseValue(r#type: UidDbalType) {
    let error = r#type
        .convert_to_database_value(&StdClass::object(PhpArray::new()), &SQLitePlatform::new())
        .unwrap_err();
    assert!(matches!(error, ConversionError::Conversion(_)), "{error:?}");
}

#[rstest]
fn testNullConversionForDatabaseValue(r#type: UidDbalType) {
    let actual = r#type
        .convert_to_database_value(&Value::Null, &SQLitePlatform::new())
        .unwrap();
    assert!(actual.is_null());
}

#[rstest]
fn testUuidInterfaceConvertsToPHPValue(r#type: UidDbalType) {
    let uuid = Value::Object(Arc::new(MockUid::default()));
    let actual = r#type
        .convert_to_php_value(&uuid, &SQLitePlatform::new())
        .unwrap();
    assert!(uuid.identical(&actual));
}

#[rstest]
fn testUuidConvertsToPHPValue(r#type: UidDbalType) {
    let uuid = r#type
        .convert_to_php_value(&Value::from(DUMMY_UUID), &SQLitePlatform::new())
        .unwrap();
    assert!(
        uuid.as_object()
            .is_some_and(|o| o.instance_of("Symfony\\Component\\Uid\\Uuid"))
    );
    assert_equals(&Value::from(DUMMY_UUID), &string(&uuid));
}

#[rstest]
fn testInvalidUuidConversionForPHPValue(r#type: UidDbalType) {
    let error = r#type
        .convert_to_php_value(&Value::from("abcdefg"), &SQLitePlatform::new())
        .unwrap_err();
    assert!(matches!(error, ConversionError::Conversion(_)), "{error:?}");
}

#[rstest]
fn testNullConversionForPHPValue(r#type: UidDbalType) {
    let actual = r#type
        .convert_to_php_value(&Value::Null, &SQLitePlatform::new())
        .unwrap();
    assert!(actual.is_null());
}

#[rstest]
fn testReturnValueIfUuidForPHPValue(r#type: UidDbalType) {
    let uuid = UidValue::value(Uid::Uuid(Uuid::v4()));
    let actual = r#type
        .convert_to_php_value(&uuid, &SQLitePlatform::new())
        .unwrap();
    assert!(uuid.identical(&actual));
}

#[rstest]
fn testGetName(r#type: UidDbalType) {
    assert_eq!(Some("uuid"), r#type.uid_type().get_name());
}

#[rstest]
#[case::postgresql(&PostgreSQLPlatform::new(), "UUID")]
#[case::sqlite(&SQLitePlatform::new(), "BLOB")]
#[case::mysql(&MySQLPlatform::new(), "BINARY(16)")]
#[case::mariadb(&MariaDBPlatform::new(), "BINARY(16)")]
fn testGetGuidTypeDeclarationSQL(
    r#type: UidDbalType,
    #[case] platform: &dyn AbstractPlatform,
    #[case] expected_declaration: &str,
) {
    let actual = r#type
        .get_sql_declaration(&php_array!["length" => 36_i64], platform)
        .unwrap();
    assert_eq!(expected_declaration, actual.to_string_lossy());
}

#[rstest]
fn testRequiresSQLCommentHint(r#type: UidDbalType) {
    assert!(
        r#type
            .uid_type()
            .requires_sql_comment_hint(&SQLitePlatform::new())
    );
}
