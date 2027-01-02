//! `DoctrineDbalAdapter` on the servers of `POSTGRES_HOST` and
//! `MYSQL_HOST` (`MYSQL_USERNAME`, `MYSQL_PASSWORD`): upstream's tests with
//! these servers. A test without its server is skipped, as upstream's.
//!
//! Upstream: symfony/cache Tests/Adapter/DoctrineDbalAdapterTest.php

use std::sync::{Arc, MutexGuard};

use php2rs_compatibility_tools::value::{PhpArray, Value, ops};
use php2rs_rustfony_cache::doctrine_dbal_adapter::{ConnOrDsn, DoctrineDbalAdapter, Options};
use php2rs_rustfony_cache::{AdapterInterface as _, CacheItem, PruneableInterface as _};
use php2rust_doctrine_dbal::schema::DefaultSchemaManagerFactory;
use php2rust_doctrine_dbal::{Configuration, Connection, DriverManager, ParameterTypes};
use psr_cache::{CacheItemInterface as _, CacheItemPoolInterface as _};
use rstest::rstest;

use crate::doctrine_dbal_adapter_test::poll;
use crate::pdo_servers_test::{env, guard};

fn connect(params: &[(&str, String)]) -> Arc<Connection> {
    let mut config = Configuration::new();
    config.set_schema_manager_factory(Arc::new(DefaultSchemaManagerFactory));
    let params: PhpArray = params
        .iter()
        .map(|(name, value)| (*name, Value::from(value.as_str())))
        .collect();
    Arc::new(DriverManager::get_connection(params, Some(config)).unwrap())
}

fn execute(conn: &Connection, sql: &str) {
    poll(conn.execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())).unwrap();
}

fn fetch_one(conn: &Connection, sql: &str) -> Value {
    let (params, types) = (PhpArray::new(), ParameterTypes::new());
    let mut result = poll(conn.execute_query(sql, &params, &types)).unwrap();
    result.fetch_one().unwrap().unwrap()
}

/// `createPostgreSQLConnection()`, without the table; `None` without a
/// server.
fn postgresql(driver: &str) -> Option<(Arc<Connection>, MutexGuard<'static, ()>)> {
    let host = env("POSTGRES_HOST")?;
    let guard = guard();
    let conn = connect(&[
        ("driver", driver.to_owned()),
        ("host", host),
        ("user", "postgres".to_owned()),
        ("password", "password".to_owned()),
    ]);
    execute(&conn, "DROP TABLE IF EXISTS cache_items");
    Some((conn, guard))
}

/// A second connection to the same server.
fn another(conn: &Connection) -> Arc<Connection> {
    Arc::new(DriverManager::get_connection(conn.get_params().clone(), None).unwrap())
}

fn pool_over(conn: &Arc<Connection>) -> DoctrineDbalAdapter {
    let connection = ConnOrDsn::Connection(Arc::clone(conn));
    DoctrineDbalAdapter::create(connection, b"", 0, Options::default(), None).unwrap()
}

fn item(pool: &DoctrineDbalAdapter) -> CacheItem {
    let mut item = pool.get_item(b"key").unwrap();
    item.set(Value::from("value"));
    item
}

/// The transaction still takes statements.
fn assert_alive(conn: &Connection) {
    assert_eq!(Value::from("alive"), fetch_one(conn, "SELECT 'alive'"));
}

#[test]
fn testClearInsidePostgreSQLTransactionDoesNotBlockOtherConnections() {
    let Some((conn, _guard)) = postgresql("pdo_pgsql") else {
        return;
    };
    let pool = pool_over(&conn);
    pool.create_table().unwrap();
    assert!(pool.save(&item(&pool)));

    let other = another(&conn);
    execute(&other, "SET statement_timeout = '1s'");
    let other_pool = pool_over(&other);

    poll(conn.begin_transaction()).unwrap();
    let cleared = pool.clear();
    let other_has_item = other_pool.has_item(b"key").unwrap();
    poll(conn.roll_back()).unwrap();
    execute(&conn, "DROP TABLE IF EXISTS cache_items");
    assert!(cleared);
    assert!(other_has_item);
}

#[test]
fn testClearKeepsTheMySQLTransactionOpen() {
    let Some(host) = env("MYSQL_HOST") else {
        return;
    };
    let _guard = guard();
    let mut params = vec![
        ("driver", "pdo_mysql".to_owned()),
        ("host", host),
        (
            "user",
            env("MYSQL_USERNAME").unwrap_or_else(|| "root".to_owned()),
        ),
        ("password", env("MYSQL_PASSWORD").unwrap_or_default()),
    ];
    let root = connect(&params);
    execute(&root, "DROP DATABASE IF EXISTS symfony_cache_test");
    execute(&root, "CREATE DATABASE symfony_cache_test");
    params.push(("dbname", "symfony_cache_test".to_owned()));
    let conn = connect(&params);

    execute(
        &conn,
        "CREATE TABLE orders (id INT PRIMARY KEY) ENGINE = InnoDB",
    );
    let pool = pool_over(&conn);
    pool.create_table().unwrap();
    assert!(pool.save(&item(&pool)));

    poll(conn.begin_transaction()).unwrap();
    execute(&conn, "INSERT INTO orders VALUES (1)");
    assert!(pool.clear());
    assert!(!pool.has_item(b"key").unwrap());
    poll(conn.roll_back()).unwrap();

    let count = fetch_one(&conn, "SELECT COUNT(*) FROM orders");
    assert_eq!(0, ops::to_int(&count));
    assert!(pool.has_item(b"key").unwrap());
    execute(&root, "DROP DATABASE symfony_cache_test");
}

/// `providePostgreSQLDrivers()`.
#[rstest]
#[case::pdo_pgsql("pdo_pgsql")]
#[case::pgsql("pgsql")]
fn testSaveCreatesTheTableInsidePostgreSQLTransaction(#[case] driver: &str) {
    let Some((conn, _guard)) = postgresql(driver) else {
        return;
    };
    let pool = pool_over(&conn);
    let item = item(&pool);

    poll(conn.begin_transaction()).unwrap();
    assert!(pool.save(&item));
    assert_alive(&conn);
    poll(conn.commit()).unwrap();

    assert_eq!(Value::from("value"), pool.get_item(b"key").unwrap().get());
    execute(&conn, "DROP TABLE IF EXISTS cache_items");
}

/// `provideOperationsOnMissingTable()`.
#[rstest]
#[case::get_item(|pool: &DoctrineDbalAdapter| { pool.get_item(b"key").unwrap(); })]
#[case::get_items(|pool: &DoctrineDbalAdapter| { pool.get_items(&[b"key1", b"key2"]).unwrap(); })]
#[case::has_item(|pool: &DoctrineDbalAdapter| { pool.has_item(b"key").unwrap(); })]
#[case::delete_item(|pool: &DoctrineDbalAdapter| { pool.delete_item(b"key").unwrap(); })]
#[case::clear(|pool: &DoctrineDbalAdapter| { pool.clear(); })]
#[case::clear_prefix(|pool: &DoctrineDbalAdapter| { pool.clear_prefix(b"prefix"); })]
#[case::prune(|pool: &DoctrineDbalAdapter| { pool.prune(); })]
fn testMissingTableDoesNotAbortPostgreSQLTransaction(#[case] operation: fn(&DoctrineDbalAdapter)) {
    let Some((conn, _guard)) = postgresql("pdo_pgsql") else {
        return;
    };
    let pool = pool_over(&conn);

    poll(conn.begin_transaction()).unwrap();
    operation(&pool);
    assert_alive(&conn);
    assert!(pool.save(&item(&pool)));
    poll(conn.commit()).unwrap();

    assert_eq!(Value::from("value"), pool.get_item(b"key").unwrap().get());
    execute(&conn, "DROP TABLE IF EXISTS cache_items");
}

#[test]
fn testFailedDeleteOfExpiredItemDoesNotAbortPostgreSQLTransaction() {
    let Some((conn, _guard)) = postgresql("pdo_pgsql") else {
        return;
    };
    let other = another(&conn);
    let pool = pool_over(&conn);
    pool.create_table().unwrap();
    execute(
        &conn,
        "INSERT INTO cache_items (item_id, item_data, item_lifetime, item_time) VALUES ('key', 'value', 1, 0)",
    );

    poll(other.begin_transaction()).unwrap();
    execute(
        &other,
        "UPDATE cache_items SET item_time = 0 WHERE item_id = 'key'",
    );

    poll(conn.begin_transaction()).unwrap();
    execute(&conn, "SET LOCAL lock_timeout = '100ms'");
    let hit = pool.get_item(b"key").unwrap().is_hit();
    assert_alive(&conn);
    poll(conn.commit()).unwrap();
    poll(other.roll_back()).unwrap();
    execute(&conn, "DROP TABLE IF EXISTS cache_items");
    assert!(!hit);
}
