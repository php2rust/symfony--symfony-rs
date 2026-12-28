//! Port of Symfony\Bridge\Doctrine\Tests\Types\AbstractUidTypeDatabaseValueTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/Types/AbstractUidTypeDatabaseValueTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_doctrine_bridge::types::abstract_uid_type::UidClass;
use php2rs_rustfony_doctrine_bridge::types::ulid_type::ulid_type;
use php2rs_rustfony_doctrine_bridge::types::uuid_type::uuid_type;
use php2rs_rustfony_doctrine_bridge::types::{AbstractUidType, UidDbalType};
use php2rust_doctrine_dbal::platforms::{
    AbstractPlatform, MariaDBPlatform, MySQLPlatform, PostgreSQLPlatform, SQLitePlatform,
};
use php2rust_doctrine_dbal::types::{ConversionError, Type};
use rstest::rstest;
use symfony_uid::uuid::{Static, UuidClass};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{AbstractUid, Ulid, Uuid};

const DUMMY_UUID_V4: &str = "826653e7-538c-427e-9fcd-7d95089068d7";

/// `class DummyUuidV7 extends UuidV7`.
const DUMMY_UUID_V7: &str = "Symfony\\Bridge\\Doctrine\\Tests\\Types\\DummyUuidV7";

/// `providePlatforms()`.
fn platforms() -> [(Box<dyn AbstractPlatform>, &'static str); 4] {
    [
        (Box::new(PostgreSQLPlatform::new()), "toRfc4122"),
        (Box::new(MySQLPlatform::new()), "toBinary"),
        (Box::new(MariaDBPlatform::new()), "toBinary"),
        (Box::new(SQLitePlatform::new()), "toBinary"),
    ]
}

/// `createUserIdType()`.
fn create_user_id_type() -> UidDbalType {
    let uid_class = UidClass::UuidVersionSubclass(UuidClass::V7, DUMMY_UUID_V7);
    let class = "Symfony\\Bridge\\Doctrine\\Types\\AbstractUidType@anonymous";
    UidDbalType::new(AbstractUidType::new(class, uid_class).named("user_id"))
}

/// `$uid->$method()`.
fn call(uid: &Value, method: &str) -> Value {
    let uid = uid.as_object().unwrap();
    uid.call_method(method, &[]).unwrap().unwrap()
}

/// Stores `uid` with `type` and loads it again, on each platform: the
/// stored value, and the class and the UUID text of the loaded one.
fn assert_round_trip(r#type: &UidDbalType, uid: &Value, loaded_class: &str) {
    for (platform, method) in platforms() {
        let stored = r#type.convert_to_database_value(uid, &*platform).unwrap();
        let loaded = r#type.convert_to_php_value(&stored, &*platform).unwrap();

        assert_eq!(call(uid, method), stored);
        assert!(loaded.as_object().unwrap().instance_of(loaded_class));
        assert_eq!(call(uid, "toRfc4122"), call(&loaded, "toRfc4122"));
    }
}

fn assert_rejects(value: &Value) {
    for (platform, _) in platforms() {
        let error = create_user_id_type()
            .convert_to_database_value(value, &*platform)
            .unwrap_err();
        assert!(matches!(error, ConversionError::Conversion(_)), "{error:?}");
    }
}

fn uuid(uuid: Uuid) -> Value {
    UidValue::value(Uid::Uuid(uuid))
}

fn ulid() -> Value {
    UidValue::value(Uid::Ulid(Ulid::new(None).unwrap()))
}

#[rstest]
fn testConvertToDatabaseValueRejectsUidObjectThatCannotBeReadBack() {
    assert_rejects(&uuid(Uuid::from_string(DUMMY_UUID_V4.as_bytes()).unwrap()));
}

#[rstest]
fn testConvertToDatabaseValueRejectsStringThatTheUidClassCannotRead() {
    assert_rejects(&Value::from(DUMMY_UUID_V4));
}

#[rstest]
fn testConvertToDatabaseValueAcceptsInstanceOfTheUidClass() {
    let class = Static::SubclassOf(UuidClass::V7, DUMMY_UUID_V7);
    let text = Uuid::v7().unwrap().to_rfc4122();
    let uid = uuid(Uuid::from_string_as(class, text.as_bytes()).unwrap());

    assert_round_trip(&create_user_id_type(), &uid, DUMMY_UUID_V7);
}

#[rstest]
fn testConvertToDatabaseValueAcceptsParentUuidThatTheUidClassCanRead() {
    assert_round_trip(
        &create_user_id_type(),
        &uuid(Uuid::v7().unwrap()),
        DUMMY_UUID_V7,
    );
}

#[rstest]
fn testUuidTypeAcceptsUuidVersionsAndUlid() {
    for uid in [uuid(Uuid::v4()), uuid(Uuid::v7().unwrap()), ulid()] {
        assert_round_trip(&uuid_type(), &uid, "Symfony\\Component\\Uid\\Uuid");
    }
}

#[rstest]
fn testUlidTypeAcceptsUlidAndUuid() {
    for uid in [ulid(), uuid(Uuid::v4()), uuid(Uuid::v7().unwrap())] {
        assert_round_trip(&ulid_type(), &uid, "Symfony\\Component\\Uid\\Ulid");
    }
}
