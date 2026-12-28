//! Port of `DataKeyStoreSchemaListenerTest`. The stub of the entity manager
//! is an entity manager on the connection of the test.
//!
//! `testCreatingOrDroppingSomeEntitiesLeavesTheTableOut` needs the schema
//! operations of doctrine/orm 3.9, which has no port.
//!
//! Upstream: symfony/doctrine-orm-key-management Tests/SchemaListener/DataKeyStoreSchemaListenerTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_rustfony_doctrine_orm_key_management::DataKeyStoreSchemaListener;
use php2rust_doctrine_dbal::schema::Schema;
use php2rust_doctrine_dbal::{Configuration, Connection};
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::tools::event::GenerateSchemaEventArgs;
use symfony_doctrine_dbal_key_management::{DataKeyStore, DataKeyStoreOptions};
use symfony_key_management::container::KmsLocator;

use crate::support;

const TABLE: &str = "key_management_data_keys";

fn connection() -> Arc<Connection> {
    support::connection(Configuration::new())
}

fn store(connection: &Arc<Connection>, table: &str) -> Arc<dyn Any + Send + Sync> {
    let options = DataKeyStoreOptions {
        table: table.into(),
        ..DataKeyStoreOptions::default()
    };
    let store = DataKeyStore::new(
        Arc::clone(connection),
        Arc::new(KmsLocator::default()),
        "app",
        "app-key",
        ["secret"],
        options,
    );
    Arc::new(store.unwrap())
}

fn event(connection: &Arc<Connection>) -> GenerateSchemaEventArgs {
    let manager = EntityManager::create(Arc::clone(connection), support::configuration(), None);
    let schema = Schema::editor().create().unwrap();
    GenerateSchemaEventArgs::new(manager.unwrap(), schema)
}

fn has_table(event: &GenerateSchemaEventArgs, table: &str) -> bool {
    event.with_schema(|schema| schema.has_table(table))
}

#[test]
fn testTheTableTheStoreNeedsJoinsTheSchema() {
    let connection = connection();
    let event = event(&connection);

    DataKeyStoreSchemaListener::new(vec![store(&connection, TABLE)])
        .post_generate_schema(&event)
        .unwrap();

    let columns = event.with_schema(|schema| {
        let table = schema.get_table(TABLE).unwrap();
        let columns = table.get_columns();
        columns
            .iter()
            .map(|column| column.get_object_name().unwrap().to_string())
            .collect::<Vec<_>>()
    });
    assert_eq!(
        columns,
        [
            "id",
            "scope",
            "key_material",
            "master_key_id",
            "client",
            "binding"
        ]
    );
}

#[test]
fn testTheConfiguredTableNameIsTheOneAdded() {
    let connection = connection();
    let event = event(&connection);

    DataKeyStoreSchemaListener::new(vec![store(&connection, "app_data_keys")])
        .post_generate_schema(&event)
        .unwrap();

    assert!(has_table(&event, "app_data_keys"));
    assert!(!has_table(&event, TABLE));
}

#[test]
fn testAStoreOfAnotherKindIsIgnored() {
    let event = event(&connection());

    DataKeyStoreSchemaListener::new(vec![Arc::new("another store")])
        .post_generate_schema(&event)
        .unwrap();

    assert_eq!(event.with_schema(|schema| schema.get_tables().len()), 0);
}

#[test]
fn testPostGenerateSchemaRespectsSchemaFilter() {
    let connection = connection();
    connection
        .get_configuration()
        .set_schema_assets_filter(Arc::new(|table: &str| table != TABLE));
    let event = event(&connection);

    DataKeyStoreSchemaListener::new(vec![store(&connection, TABLE)])
        .post_generate_schema(&event)
        .unwrap();

    assert!(!has_table(&event, TABLE));
}
