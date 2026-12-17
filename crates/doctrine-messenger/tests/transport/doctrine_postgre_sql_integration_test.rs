//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrinePostgreSqlIntegrationTest.php.
//!
//! Needs `POSTGRES_HOST` (user `postgres`, password `password`); skips
//! without it.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrinePostgreSqlIntegrationTest.php

use std::sync::Arc;

use php_value::Value;
use symfony_doctrine_messenger::transport::{
    ConnectionInterface, DbalConnection, PostgreSqlConnection,
};

use crate::support::{drop_queue_table, map, postgre_sql_driver_connection, send_and_get, serial};

fn table(extra: Vec<(&str, Value)>) -> php_value::PhpArray {
    let mut configuration = map(extra);
    configuration.insert("table_name", Value::from("queue_table"));
    configuration
}

#[test]
fn testPostgreSqlConnectionSendAndGet() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("POSTGRES_HOST") else {
        return;
    };
    let connection = PostgreSqlConnection::new(
        table(vec![]),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );
    connection.setup().unwrap();

    send_and_get(&connection, &connection);

    drop(connection);
    drop_queue_table(&driver);
}

#[test]
fn testSkipLocked() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("POSTGRES_HOST") else {
        return;
    };
    let setup = PostgreSqlConnection::new(
        table(vec![]),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );
    setup.setup().unwrap();

    let connection = PostgreSqlConnection::new(
        table(vec![("skip_locked", Value::Bool(true))]),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );

    send_and_get(&connection, &connection);

    drop(connection);
    drop(setup);
    drop_queue_table(&driver);
}
