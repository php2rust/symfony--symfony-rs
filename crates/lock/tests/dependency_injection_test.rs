//! `StoreFactory::createStore()` as a container's factory.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_lock::dependency_injection::{
    STORE_FACTORY, create_store, register_classes, store_of, with_create_store,
};
use php2rs_rustfony_lock::store::doctrine_dbal_store::DoctrineDbalStore;
use php2rs_rustfony_lock::store::{InMemoryStore, in_memory_store};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;

/// `StoreFactory::createStore($connection)` of `registry`.
fn create(registry: &ClassRegistry, connection: impl Into<Value>) -> Result<Value> {
    let factory = registry.class(STORE_FACTORY).unwrap();
    let method = factory
        .methods
        .iter()
        .find(|method| method.name == "createStore")
        .unwrap();
    let arguments: PhpArray = php_array![connection.into()];
    method.implementation.as_ref().unwrap().call(&arguments)
}

fn registry() -> ClassRegistry {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    registry
}

#[test]
fn a_dsn_gives_the_store_of_its_class() {
    let store = create(&registry(), "in-memory").unwrap();
    assert_eq!(store.debug_type(), in_memory_store::CLASS);
    assert!(store_of(&store).unwrap().as_any().is_none());
}

#[test]
fn a_dbal_store_is_known_by_its_class() {
    let store = create(&registry(), "sqlite3://localhost/:memory:").unwrap();
    let store = store_of(&store).unwrap();
    let store = store.as_any().unwrap().downcast_ref::<DoctrineDbalStore>();
    assert!(store.is_some());
}

#[test]
fn an_unknown_dsn_and_object_give_upstream_s_messages() {
    let error = create(&registry(), "bogus").unwrap_err();
    assert_eq!(error.message(), "No lock store supports the given DSN.");

    let object = Value::Object(Arc::new(StdClass::from_array(PhpArray::new())));
    let error = create(&registry(), object).unwrap_err();
    assert_eq!(error.message(), "Unsupported Connection: \"stdClass\".");
}

#[test]
fn a_crate_with_a_connection_object_gives_its_store() {
    let mut registry = registry();
    with_create_store(&mut registry, |arguments| {
        create_store(arguments, |connection, _| {
            connection
                .as_object()
                .map(|_| Ok(Arc::new(InMemoryStore::new()) as _))
        })
    });
    let object = Value::Object(Arc::new(StdClass::from_array(PhpArray::new())));
    let store = create(&registry, object).unwrap();
    assert_eq!(store.debug_type(), in_memory_store::CLASS);
    assert!(create(&registry, "null").is_ok());
}
