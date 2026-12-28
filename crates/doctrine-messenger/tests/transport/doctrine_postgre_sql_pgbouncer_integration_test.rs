//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrinePostgreSqlPgbouncerIntegrationTest.php.
//!
//! Needs `PGBOUNCER_HOST`; skips without it.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrinePostgreSqlPgbouncerIntegrationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_doctrine_messenger::transport::{
    ConnectionInterface, DbalConnection, PostgreSqlConnection,
};

use crate::support::{drop_queue_table, map, postgre_sql_driver_connection, send_and_get, serial};

fn connection(driver: &Arc<php2rust_doctrine_dbal::Connection>) -> PostgreSqlConnection {
    PostgreSqlConnection::new(
        map(vec![("table_name", Value::from("queue_table"))]),
        Arc::clone(driver) as Arc<dyn DbalConnection>,
    )
}

#[test]
fn testSendAndGetWithAutoSetupEnabledAndNotSetupAlready() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("PGBOUNCER_HOST") else {
        return;
    };
    let connection = connection(&driver);

    send_and_get(&connection, &connection);

    drop(connection);
    drop_queue_table(&driver);
}

#[test]
fn testSendAndGetWithAutoSetupEnabledAndSetupAlready() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("PGBOUNCER_HOST") else {
        return;
    };
    let connection = connection(&driver);
    connection.setup().unwrap();

    send_and_get(&connection, &connection);

    drop(connection);
    drop_queue_table(&driver);
}
