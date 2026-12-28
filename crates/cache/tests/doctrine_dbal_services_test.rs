//! `DoctrineDbalAdapter` as a container service.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_cache::dependency_injection::{
    doctrine_dbal_services, pool_of, register_classes,
};
use php2rs_rustfony_cache::doctrine_dbal_adapter::{self, DoctrineDbalAdapterObject};
use php2rust_doctrine_dbal::DriverManager;
use symfony_dependency_injection::class_metadata::ClassRegistry;

#[test]
fn a_dsn_and_a_connection_object_give_a_pool() {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let object = Value::Object(Arc::new(StdClass::from_array(PhpArray::new())));
    let new = |registry: &ClassRegistry, connection: Value| {
        let class = registry.class(doctrine_dbal_adapter::CLASS).unwrap();
        let options = php_array!["db_table" => "pool"];
        class
            .constructor
            .as_ref()
            .unwrap()
            .call(&php_array![connection, "ns", 0, options])
    };

    let error = new(&registry, object.clone()).unwrap_err();
    assert_eq!(error.class(), "TypeError");
    let pool = new(&registry, Value::from("sqlite3://localhost/:memory:")).unwrap();
    assert!(pool_of(&pool).is_some());

    let mut params = PhpArray::new();
    params.insert("driver", Value::from("pdo_sqlite"));
    params.insert("memory", Value::Bool(true));
    let connection = Arc::new(DriverManager::get_connection(params, None).unwrap());
    doctrine_dbal_services::register_classes(&mut registry, move |value| {
        value.as_object().map(|_| Arc::clone(&connection))
    });
    let pool = new(&registry, object).unwrap();
    let adapter = pool
        .as_object()
        .and_then(|object| object.downcast_ref::<DoctrineDbalAdapterObject>())
        .unwrap();
    adapter.0.create_table().unwrap();
}
