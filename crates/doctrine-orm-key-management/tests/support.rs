//! What the tests share: the entities of `Tests/Fixtures`
//! (`tests/data/fixtures.json`, recorded by
//! `scripts/record.sh doctrine-orm-key-management-fixtures`), and entity
//! managers on an in-memory `SQLite` database.
//!
//! Upstream: none

use std::fmt::Debug;
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value, php_array};
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::{
    Configuration as DbalConfiguration, Connection, DriverManager, Exception, ParameterTypes,
};
use php2rust_doctrine_orm::collection_object::downcast;
use php2rust_doctrine_orm::configuration::Configuration;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::mapping::ClassMetadata;
use php2rust_doctrine_orm::mapping::driver::AttributeDriver;
use php2rust_doctrine_orm::object::EntityObject;
use php2rust_doctrine_orm::orm_setup::ORMSetup;
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::schema_tool::SchemaTool;
use symfony_doctrine_bridge::test::recorded_classes;
use symfony_key_management::exception::is_a;

const FIXTURES: &str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\Tests\\Fixtures\\";

/// The class name of the fixture `short`, after the declaration of all of
/// them.
pub fn fixture(short: &str) -> String {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        recorded_classes::declare(include_str!("data/fixtures.json")).unwrap();
    });
    format!("{FIXTURES}{short}")
}

/// `new $class()`: also what the constructors of the fixtures do, which is
/// to make their embeddables.
pub fn entity(short: &str, properties: &[(&str, &str)]) -> Object {
    let object = EntityObject::object(&fixture(short)).unwrap();
    match short {
        "Automatic\\NamedRecord" => {
            for name in ["delivery", "billing"] {
                let address = entity("Automatic\\SecretAddress", &[]);
                set(&object, name, Value::Object(address));
            }
        }
        "EncryptedColumnsEntity" => {
            let address = entity("EncryptedColumnsAddress", &[]);
            set(&object, "address", Value::Object(address));
        }
        _ => {}
    }
    for (name, value) in properties {
        set(&object, name, Value::from(*value));
    }
    object
}

/// `$object->$name = $value`.
pub fn set(object: &Object, name: &str, value: Value) {
    let entity = downcast::<EntityObject>(object).unwrap();
    assert!(entity.assign(name, value).unwrap(), "no property {name}");
}

/// `$object->$name`.
pub fn get(object: &Object, name: &str) -> Value {
    let entity = downcast::<EntityObject>(object).unwrap();
    entity.read(name).unwrap().unwrap()
}

/// `$object->$name`, an object.
pub fn get_object(object: &Object, name: &str) -> Object {
    match get(object, name) {
        Value::Object(object) => object,
        value => panic!("an object expected, got {value:?}"),
    }
}

/// `expectException($class)` and `expectExceptionMessage($message)`.
#[track_caller]
pub fn assert_throws<T: Debug>(class: &str, message: &str, result: Result<T, Thrown>) {
    let e = result.unwrap_err();
    let given = e.message.to_string_lossy();
    assert!(
        is_a(&e, class) && given.contains(message),
        "{class}: {message:?} expected, got {e:?}"
    );
}

fn dbal<T>(future: impl Future<Output = Result<T, Exception>>) -> T {
    run_now(async { Ok(future.await) }).unwrap().unwrap()
}

/// The connection to the in-memory database that the tests use.
pub fn connection(configuration: DbalConfiguration) -> Arc<Connection> {
    let parameters = php_array!["driver" => "pdo_sqlite", "memory" => true];
    Arc::new(DriverManager::get_connection(parameters, Some(configuration)).unwrap())
}

/// `$connection->fetchOne($query)`.
pub fn fetch_one(connection: &Connection, query: &str) -> Value {
    dbal(connection.fetch_one(query, &PhpArray::new(), &ParameterTypes::new())).unwrap()
}

/// `$connection->fetchAssociative($query)`.
pub fn fetch_associative(connection: &Connection, query: &str) -> PhpArray {
    dbal(connection.fetch_associative(query, &PhpArray::new(), &ParameterTypes::new())).unwrap()
}

/// `$connection->executeStatement($statement)`.
pub fn execute(connection: &Connection, statement: &str) {
    dbal(connection.execute_statement(statement, &PhpArray::new(), &ParameterTypes::new()));
}

/// `$connection->getDatabasePlatform()`.
pub fn platform(connection: &Connection) -> &(dyn AbstractPlatform + Send + Sync) {
    dbal(connection.get_database_platform())
}

/// `$row[$column]`.
pub fn column<'a>(row: &'a PhpArray, column: &str) -> &'a Value {
    row.get(&Key::from(column)).unwrap()
}

/// The configuration of the ORM that the tests share.
pub fn configuration() -> Configuration {
    fixture("");
    let config = ORMSetup::create_configuration(true, None, None).unwrap();
    let driver = AttributeDriver::new(Vec::<String>::new(), true).unwrap();
    config.set_metadata_driver_impl(Arc::new(driver));
    config.set_use_schema_editor_api(true);
    config.enable_native_lazy_objects(true).unwrap();
    config
}

/// `$manager->getClassMetadata($class)` of the fixture `short`.
pub fn metadata(manager: &dyn EntityManagerInterface, short: &str) -> Arc<ClassMetadata> {
    manager.get_class_metadata(&fixture(short)).unwrap()
}

/// `(new SchemaTool($manager))->createSchema([...])` of the fixtures.
pub fn create_schema(manager: &Arc<dyn EntityManagerInterface>, shorts: &[&str]) {
    let classes: Vec<_> = shorts
        .iter()
        .map(|short| metadata(&**manager, short))
        .collect();
    run_now(SchemaTool::new(manager).create_schema(&classes)).unwrap();
}

/// `$manager->persist(...)` of each entity, then `$manager->flush()`.
pub fn save(manager: &dyn EntityManagerInterface, entities: &[&Object]) {
    for entity in entities {
        manager.persist(entity).unwrap();
    }
    run_now(manager.flush()).unwrap();
}

/// `$manager->find($class, 1)` of the fixture `short`.
pub fn try_find(
    manager: &dyn EntityManagerInterface,
    short: &str,
) -> Result<Option<Object>, Thrown> {
    run_now(manager.find(&fixture(short), Value::Int(1)))
}

/// `$manager->find($class, 1)` of the fixture `short`, which exists.
pub fn find(manager: &dyn EntityManagerInterface, short: &str) -> Object {
    try_find(manager, short).unwrap().unwrap()
}

/// The turn of a test that changes the global type registry: PHPUnit runs
/// the tests one after the other.
pub fn global_types() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `assertSame($expected, $value)` for a text.
#[track_caller]
pub fn assert_text(expected: &str, value: &Value) {
    assert_eq!(*value, Value::from(expected));
}
