//! Port of Symfony\Bridge\Doctrine\Tests\DoctrineTestHelper: entity
//! managers on an in-memory `SQLite` database with the attribute mapping of
//! the test fixtures (`tests/data/fixtures.json`, recorded by
//! `scripts/record.sh doctrine-bridge-fixtures`).
//!
//! Upstream: symfony/doctrine-bridge Tests/DoctrineTestHelper.php

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_doctrine_bridge::test::recorded_classes;
use php2rust_doctrine_dbal::DriverManager;
use php2rust_doctrine_dbal::types::{GuidType, TypeArgument, add_type, has_type};
use php2rust_doctrine_event_manager::EventManager;
use php2rust_doctrine_orm::collection_object::downcast;
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::mapping::driver::AttributeDriver;
use php2rust_doctrine_orm::object::{EntityObject, method, register_method};

/// The fixtures' namespace.
pub const FIXTURES: &str = "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\";

/// Declares the recorded fixtures, once per process, and the `uuid` type
/// as `GuidType` (the type the tests' `tearDown()` leaves registered).
pub fn declare_fixtures() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        recorded_classes::declare(include_str!("data/fixtures.json")).unwrap();
        register_methods();
        if !has_type("uuid") {
            add_type("uuid", TypeArgument::Instance(Arc::new(GuidType))).unwrap();
        }
    });
}

/// `$this->$property` of an entity.
fn read(this: &Object, property: &str) -> Value {
    downcast::<EntityObject>(this)
        .and_then(|entity| entity.get(property))
        .unwrap_or(Value::Null)
}

/// `(string) $value`.
fn string(value: &Value) -> Value {
    value
        .to_php_string()
        .map_or_else(|| Value::from(""), Value::from)
}

/// The fixtures' `__toString()` bodies.
fn register_methods() {
    for short in [
        "CompositeIntIdEntity",
        "CompositeStringIdEntity",
        "Person",
        "SingleAssociationToIntIdEntity",
        "SingleIntIdEntity",
        "SingleIntIdWithPrivateNameEntity",
        "SingleStringCastableIdEntity",
        "SingleStringIdEntity",
    ] {
        register_method(
            &format!("{FIXTURES}{short}"),
            "__toString",
            method(|this, _| Ok(string(&read(this, "name")))),
        );
    }
    // SingleStringCastableIdEntity's id: StringCastableObjectIdentity.
    register_method(
        &format!("{FIXTURES}StringCastableObjectIdentity"),
        "__toString",
        method(|this, _| Ok(string(&read(this, "id")))),
    );
}

/// `createTestConfiguration()`.
pub fn create_test_configuration() -> Configuration {
    declare_fixtures();
    let config = Configuration::new();
    config.set_metadata_driver_impl(Arc::new(
        AttributeDriver::new(Vec::<String>::new(), true).unwrap(),
    ));
    config.enable_native_lazy_objects(true).unwrap();
    config
}

/// `createTestEntityManager($config)`.
pub fn create_test_entity_manager(config: Option<Configuration>) -> Arc<EntityManager> {
    let config = config.unwrap_or_else(create_test_configuration);
    let mut params = PhpArray::new();
    params.insert("driver", Value::string("pdo_sqlite"));
    params.insert("memory", Value::Bool(true));
    let connection = Arc::new(DriverManager::get_connection(params, None).unwrap());
    EntityManager::create(connection, config, Some(Arc::new(EventManager::new()))).unwrap()
}

/// `new $class(...)` for a fixture: its constructor's assignments of
/// `properties`.
pub fn fixture(short: &str, properties: &[(&str, Value)]) -> Object {
    declare_fixtures();
    let object = EntityObject::object(&format!("{FIXTURES}{short}")).unwrap();
    let entity = downcast::<EntityObject>(&object).unwrap();
    for (name, value) in properties {
        assert!(
            entity.assign(name, value.clone()).unwrap(),
            "no property {name}"
        );
    }
    object
}
