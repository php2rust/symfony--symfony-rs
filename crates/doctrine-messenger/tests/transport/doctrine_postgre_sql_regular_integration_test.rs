//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrinePostgreSqlRegularIntegrationTest.php.
//!
//! A Doctrine PostgreSQL connection without `PostgreSqlConnection` (the
//! one `use_notify` uses). Needs `POSTGRES_HOST`; skips without it.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrinePostgreSqlRegularIntegrationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_doctrine_messenger::transport::{
    Connection, ConnectionInterface, DbalConnection,
};

use crate::support::{drop_queue_table, map, postgre_sql_driver_connection, send_and_get, serial};

fn connection(
    extra: Vec<(&str, Value)>,
    driver: &Arc<php2rust_doctrine_dbal::Connection>,
) -> Connection {
    let mut configuration = map(extra);
    configuration.insert("table_name", Value::from("queue_table"));
    Connection::new(configuration, Arc::clone(driver) as Arc<dyn DbalConnection>)
}

#[test]
fn testSendAndGetWithAutoSetupEnabledAndNotSetupAlready() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("POSTGRES_HOST") else {
        return;
    };
    let connection = connection(vec![], &driver);

    send_and_get(&connection, &connection);

    drop_queue_table(&driver);
}

#[test]
fn testSendAndGetWithAutoSetupEnabledAndSetupAlready() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("POSTGRES_HOST") else {
        return;
    };
    let connection = connection(vec![], &driver);
    connection.setup().unwrap();

    send_and_get(&connection, &connection);

    drop_queue_table(&driver);
}

#[test]
fn testSendAndGetWithSkipLockedEnabled() {
    let _serial = serial();
    let Some(driver) = postgre_sql_driver_connection("POSTGRES_HOST") else {
        return;
    };
    let default = connection(vec![], &driver);
    let skip_locked = connection(vec![("skip_locked", Value::Bool(true))], &driver);
    skip_locked.setup().unwrap();

    send_and_get(&skip_locked, &default);

    drop_queue_table(&driver);
}
