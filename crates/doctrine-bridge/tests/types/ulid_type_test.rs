//! Port of Symfony\Bridge\Doctrine\Tests\Types\UlidTypeTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/Types/UlidTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::types::UidDbalType;
use php2rs_rustfony_doctrine_bridge::types::ulid_type::ulid_type;
use php2rust_doctrine_dbal::platforms::{
    AbstractPlatform, MariaDBPlatform, MySQLPlatform, PostgreSQLPlatform, SQLitePlatform,
};
use php2rust_doctrine_dbal::types::{ConversionError, Type};
use rstest::{fixture, rstest};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Ulid};

use super::mock_uid::MockUid;

const DUMMY_ULID: &str = "01EEDQEK6ZAZE93J8KG5B4MBJC";

#[fixture]
fn r#type() -> UidDbalType {
    ulid_type()
}

/// `Ulid::fromString($ulid)` as a value.
fn ulid(text: &str) -> Value {
    UidValue::value(Uid::Ulid(Ulid::from_string(text.as_bytes()).unwrap()))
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
fn testUlidConvertsToDatabaseValue(r#type: UidDbalType) {
    let ulid = ulid(DUMMY_ULID);
    let expected = ulid
        .as_object()
        .unwrap()
        .call_method("toRfc4122", &[])
        .unwrap()
        .unwrap();
    let actual = r#type
        .convert_to_database_value(&ulid, &PostgreSQLPlatform::new())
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
fn testUlidInterfaceConvertsToDatabaseValue(r#type: UidDbalType) {
    let rfc4122 = Ulid::from_string(DUMMY_ULID.as_bytes())
        .unwrap()
        .to_rfc4122();
    mock_converts(
        &r#type,
        "toRfc4122",
        rfc4122.as_bytes(),
        &PostgreSQLPlatform::new(),
    );
}

#[rstest]
fn testUlidStringConvertsToDatabaseValue(r#type: UidDbalType) {
    let expected = ulid(DUMMY_ULID)
        .as_object()
        .unwrap()
        .call_method("toRfc4122", &[])
        .unwrap()
        .unwrap();
    let actual = r#type
        .convert_to_database_value(&Value::from(DUMMY_ULID), &PostgreSQLPlatform::new())
        .unwrap();
    assert_equals(&expected, &actual);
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
fn testUlidInterfaceConvertsToPHPValue(r#type: UidDbalType) {
    let ulid = Value::Object(Arc::new(MockUid::default()));
    let actual = r#type
        .convert_to_php_value(&ulid, &SQLitePlatform::new())
        .unwrap();
    assert!(ulid.identical(&actual));
}

#[rstest]
fn testUlidConvertsToPHPValue(r#type: UidDbalType) {
    let ulid = r#type
        .convert_to_php_value(&Value::from(DUMMY_ULID), &SQLitePlatform::new())
        .unwrap();
    assert!(
        ulid.as_object()
            .is_some_and(|o| o.instance_of("Symfony\\Component\\Uid\\Ulid"))
    );
    assert_equals(&Value::from(DUMMY_ULID), &string(&ulid));
}

#[rstest]
fn testInvalidUlidConversionForPHPValue(r#type: UidDbalType) {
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
fn testReturnValueIfUlidForPHPValue(r#type: UidDbalType) {
    let ulid = UidValue::value(Uid::Ulid(Ulid::new(None).unwrap()));
    let actual = r#type
        .convert_to_php_value(&ulid, &SQLitePlatform::new())
        .unwrap();
    assert!(ulid.identical(&actual));
}

#[rstest]
fn testGetName(r#type: UidDbalType) {
    assert_eq!(Some("ulid"), r#type.uid_type().get_name());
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
