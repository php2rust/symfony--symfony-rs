//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrinePostgreSqlFilterIntegrationTest.php.
//!
//! Checks on a PostgreSQL connection whether the Doctrine asset filter
//! works as expected. Needs `POSTGRES_HOST`; skips without it.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrinePostgreSqlFilterIntegrationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_doctrine_messenger::transport::dbal::run;
use php2rs_rustfony_doctrine_messenger::transport::{
    ConnectionInterface, DbalConnection, PostgreSqlConnection,
};
use php2rust_doctrine_dbal::schema::{AbstractSchemaManager, Column, Sequence, Table};
use php2rust_doctrine_dbal::types::Types;

use crate::support::{map, postgre_sql_driver_connection, serial};

type DbalConn = php2rust_doctrine_dbal::Connection;

fn tables_exist(driver: &DbalConn, name: &str) -> bool {
    let schema_manager = run(driver.create_schema_manager()).unwrap();
    run(schema_manager.tables_exist(&[name])).unwrap()
}

/// `hasSequence($name)`.
fn has_sequence(driver: &DbalConn, name: &str) -> bool {
    let schema_manager = run(driver.create_schema_manager()).unwrap();
    run(schema_manager.list_sequences())
        .unwrap()
        .iter()
        .any(|sequence| sequence.get_object_name().unwrap().to_string() == name)
}

/// `createAssets()`.
fn create_assets(driver: &DbalConn) {
    remove_assets(driver);

    let table = Table::editor()
        .set_unquoted_name("app_table", None)
        .add_column(
            Column::editor()
                .set_unquoted_name("id")
                .set_type_name(Types::INTEGER)
                .create()
                .unwrap(),
        )
        .create()
        .unwrap();

    let schema_manager = run(driver.create_schema_manager()).unwrap();
    run(schema_manager.create_table(&table)).unwrap();
    run(schema_manager.create_sequence(&Sequence::new("app_table_id"))).unwrap();
}

/// `removeAssets()`.
fn remove_assets(driver: &DbalConn) {
    let schema_manager = run(driver.create_schema_manager()).unwrap();

    if tables_exist(driver, "queue_table") {
        run(schema_manager.drop_table("queue_table")).unwrap();
    }

    if tables_exist(driver, "app_table") {
        run(schema_manager.drop_table("app_table")).unwrap();
    }

    if has_sequence(driver, "app_table_id") {
        run(schema_manager.drop_sequence("app_table_id")).unwrap();
    }
}

#[test]
fn testFilterAssets() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("POSTGRES_HOST") else {
        return;
    };
    create_assets(&driver);

    assert!(!tables_exist(&driver, "queue_table"));
    assert!(tables_exist(&driver, "app_table"));
    assert!(has_sequence(&driver, "app_table_id"));

    let connection = PostgreSqlConnection::new(
        map(vec![("table_name", Value::from("queue_table"))]),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );
    connection.setup().unwrap();

    assert!(tables_exist(&driver, "queue_table"));
    assert!(tables_exist(&driver, "app_table"));
    assert!(has_sequence(&driver, "app_table_id"));

    drop(connection);
    remove_assets(&driver);
    driver.close();
}
