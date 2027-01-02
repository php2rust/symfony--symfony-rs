//! `PdoAdapter` and `PdoTagAwareAdapter` on the servers of
//! `POSTGRES_HOST` and `MYSQL_HOST` (`MYSQL_USERNAME`, `MYSQL_PASSWORD`):
//! upstream's tests with these servers, and the same operations on both
//! servers. A test without its server is skipped, as upstream's.
//!
//! Upstream: symfony/cache Tests/Adapter/AbstractPdoAdapterTestCase.php Tests/Adapter/PdoAdapterTest.php Tests/Adapter/PdoTagAwareAdapterTest.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::clock::sleep;
use php2rs_compatibility_tools::value::{PhpArray, Value, ops};
use php2rs_rustfony_cache::pdo_adapter::{ConnOrDsn, Options, PdoAdapter, PdoConnection};
use php2rs_rustfony_cache::pdo_tag_aware_adapter::{PdoTagAwareAdapter, TagOptions};
use php2rs_rustfony_cache::{
    AdapterInterface, CacheItem, PruneableInterface, TagAwareAdapterInterface,
};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use rstest::rstest;
use symfony_cache_contracts::ItemInterface;

use crate::adapter_test_case::time_sensitive;

/// A server, which one test uses at a time.
struct Server {
    dsn: String,
    options: Options,
    _guard: MutexGuard<'static, ()>,
}

/// Holds the servers for one test, here and in
/// `doctrine_dbal_servers_test`: the tests use the same tables.
pub fn guard() -> MutexGuard<'static, ()> {
    static GUARD: Mutex<()> = Mutex::new(());
    GUARD.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    PostgreSql,
    MySql,
}

pub fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

impl Server {
    fn new(kind: Kind) -> Option<Self> {
        let (dsn, options) = match kind {
            Kind::PostgreSql => {
                let host = env("POSTGRES_HOST")?;
                let dsn = format!("pgsql:host={host};user=postgres;password=password");
                (dsn, PhpArray::new())
            }
            Kind::MySql => {
                let host = env("MYSQL_HOST")?;
                let dsn = format!("mysql:host={host};dbname=pdo_cache_test");
                let user = env("MYSQL_USERNAME").unwrap_or_else(|| "root".to_owned());
                let password = env("MYSQL_PASSWORD").unwrap_or_default();
                let mut options = PhpArray::new();
                options.insert("db_username", Value::from(user));
                options.insert("db_password", Value::from(password));
                (dsn, options)
            }
        };
        let server = Self {
            dsn,
            options: Options::from_array(&options),
            _guard: guard(),
        };
        if matches!(kind, Kind::MySql) {
            let dsn = server.dsn.replace(";dbname=pdo_cache_test", "");
            let pool =
                PdoAdapter::create(ConnOrDsn::Dsn(dsn), b"", 0, server.options.clone(), None);
            let pdo = pool.unwrap().get_connection().unwrap();
            pdo.exec("CREATE DATABASE IF NOT EXISTS pdo_cache_test")
                .unwrap();
        }
        server.drop_tables();
        Some(server)
    }

    fn pool(&self, namespace: &[u8]) -> PdoAdapter {
        let dsn = ConnOrDsn::Dsn(self.dsn.clone());
        PdoAdapter::create(dsn, namespace, 0, self.options.clone(), None).unwrap()
    }

    fn pdo(&self) -> PdoConnection {
        self.pool(b"").get_connection().unwrap()
    }

    fn drop_tables(&self) {
        let pdo = self.pdo();
        for table in ["cache_items", "cache_tags"] {
            pdo.exec(&format!("DROP TABLE IF EXISTS {table}")).unwrap();
        }
    }

    fn count(&self) -> i64 {
        let rows = self.pdo().execute("SELECT COUNT(*) FROM cache_items", &[]);
        ops::to_int(&rows.unwrap()[0][0])
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.drop_tables();
        }
    }
}

fn save(pool: &impl AdapterInterface, key: &[u8], value: Value, seconds: Option<i64>) {
    let mut item = pool.get_item(key).unwrap();
    item.set(value);
    if let Some(seconds) = seconds {
        item.expires_after(Some(Ttl::Seconds(seconds)));
    }
    assert!(pool.save(&item));
}

#[test]
fn testDsnWithPostgreSQL() {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    save(&server.pool(b""), b"key", Value::from("value"), None);
}

#[rstest]
#[case::postgresql(Kind::PostgreSql)]
#[case::mysql(Kind::MySql)]
fn testLifetimeEndingAfter2038(#[case] kind: Kind) {
    let Some(server) = Server::new(kind) else {
        return;
    };
    let _clock = time_sensitive();
    let pool = server.pool(b"");
    save(&pool, b"long", Value::from("value"), Some(86400 * 365 * 20));
    save(&pool, b"short", Value::from("value"), Some(1));

    sleep(2);

    assert!(pool.get_item(b"long").unwrap().is_hit());
    assert!(pool.has_item(b"long").unwrap());
    assert!(pool.prune());
    assert_eq!(1, server.count());
}

#[rstest]
#[case::postgresql(Kind::PostgreSql)]
#[case::mysql(Kind::MySql)]
fn operations(#[case] kind: Kind) {
    let Some(server) = Server::new(kind) else {
        return;
    };
    let pool = server.pool(b"ns");
    let other = server.pool(b"n");
    // Bytes that are not text, and a second value for the same key.
    let binary = Value::String(vec![0, 0xff, b'\'', b'\\', 0x80].into());
    for value in [Value::from("first"), binary] {
        save(&pool, b"key", value.clone(), None);
        assert_eq!(value, server.pool(b"ns").get_item(b"key").unwrap().get());
    }
    save(&pool, b"caf\xc3\xa9", Value::Int(1), None);
    save(&other, b"key", Value::Int(2), None);
    assert_eq!(3, server.count());

    assert!(pool.delete_item(b"caf\xc3\xa9").unwrap());
    assert!(!pool.has_item(b"caf\xc3\xa9").unwrap());
    // The namespace `n` does not contain the one of the other pool.
    assert!(other.clear());
    assert!(pool.has_item(b"key").unwrap());
    assert!(!other.has_item(b"key").unwrap());
    assert!(server.pool(b"").clear());
    assert_eq!(0, server.count());
}

#[rstest]
#[case::postgresql(Kind::PostgreSql)]
#[case::mysql(Kind::MySql)]
fn tags(#[case] kind: Kind) {
    let Some(server) = Server::new(kind) else {
        return;
    };
    let dsn = ConnOrDsn::Dsn(server.dsn.clone());
    let pool = PdoTagAwareAdapter::create(
        dsn,
        b"ns",
        0,
        server.options.clone(),
        TagOptions::default(),
        None,
    )
    .unwrap();
    for (key, tag) in [(b"a", "red"), (b"b", "blue")] {
        let mut item = pool.get_item(key).unwrap();
        item.set(Value::Int(1));
        item.tag(&Value::from(tag)).unwrap();
        assert!(pool.save(&item));
    }
    assert!(pool.invalidate_tags(&[b"red"]).unwrap());
    assert!(!pool.has_item(b"a").unwrap());
    assert!(pool.has_item(b"b").unwrap());
    assert!(pool.prune());
}

/// `new PdoAdapter($pdo)`.
fn pool_over(pdo: &PdoConnection) -> PdoAdapter {
    let connection = ConnOrDsn::Pdo(pdo.clone());
    PdoAdapter::create(connection, b"", 0, Options::default(), None).unwrap()
}

fn fetch_column(pdo: &PdoConnection, sql: &str) -> Value {
    pdo.execute(sql, &[]).unwrap()[0][0].clone()
}

/// The transaction still takes statements.
fn assert_alive(pdo: &PdoConnection) {
    assert_eq!(Value::from("alive"), fetch_column(pdo, "SELECT 'alive'"));
}

fn item(pool: &impl AdapterInterface, value: &str) -> CacheItem {
    let mut item = pool.get_item(b"key").unwrap();
    item.set(Value::from(value));
    item
}

#[test]
fn testReconnectsAfterPostgreSQLEndedTheConnection() {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    let pdo = server.pdo();
    let dsn = format!("{};application_name=sf_pdo_adapter", server.dsn);
    let cache = PdoAdapter::create(ConnOrDsn::Dsn(dsn), b"", 0, Options::default(), None).unwrap();
    save(&cache, b"foo", Value::from("bar"), None);
    let terminate = "SELECT pg_terminate_backend(pid, 5000) FROM pg_stat_activity WHERE application_name = 'sf_pdo_adapter'";
    assert_eq!(Value::Bool(true), fetch_column(&pdo, terminate));
    std::thread::sleep(std::time::Duration::from_millis(1100));

    assert!(cache.has_item(b"foo").unwrap());
}

#[test]
fn testClearInsidePostgreSQLTransactionDoesNotBlockOtherConnections() {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    let pdo = server.pdo();
    let pool = pool_over(&pdo);
    pool.create_table().unwrap();
    assert!(pool.save(&item(&pool, "value")));

    let other = server.pdo();
    other.exec("SET statement_timeout = '1s'").unwrap();
    let other_pool = pool_over(&other);

    pdo.begin_transaction().unwrap();
    let cleared = pool.clear();
    let other_has_item = other_pool.has_item(b"key").unwrap();
    pdo.roll_back().unwrap();
    assert!(cleared);
    assert!(other_has_item);
}

#[test]
fn testClearKeepsTheMySQLTransactionOpen() {
    let Some(server) = Server::new(Kind::MySql) else {
        return;
    };
    let pdo = server.pdo();
    pdo.exec("DROP TABLE IF EXISTS orders").unwrap();
    pdo.exec("CREATE TABLE orders (id INT PRIMARY KEY) ENGINE = InnoDB")
        .unwrap();
    let pool = pool_over(&pdo);
    pool.create_table().unwrap();
    assert!(pool.save(&item(&pool, "value")));

    pdo.begin_transaction().unwrap();
    pdo.exec("INSERT INTO orders VALUES (1)").unwrap();
    assert!(pool.clear());
    assert!(!pool.has_item(b"key").unwrap());
    assert!(pdo.in_transaction());
    pdo.roll_back().unwrap();

    let count = fetch_column(&pdo, "SELECT COUNT(*) FROM orders");
    pdo.exec("DROP TABLE orders").unwrap();
    assert_eq!(0, ops::to_int(&count));
    assert!(pool.has_item(b"key").unwrap());
}

#[test]
fn testSaveCreatesTheTableInsidePostgreSQLTransaction() {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    let pdo = server.pdo();
    let pool = pool_over(&pdo);
    let item = item(&pool, "value");

    pdo.begin_transaction().unwrap();
    assert!(pool.save(&item));
    assert_alive(&pdo);
    pdo.commit().unwrap();

    assert_eq!(Value::from("value"), pool.get_item(b"key").unwrap().get());
}

#[test]
fn testFailedSaveDoesNotAbortPostgreSQLTransaction() {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    let (pdo, other) = (server.pdo(), server.pdo());
    let pool = pool_over(&pdo);
    pool.create_table().unwrap();
    let other_pool = pool_over(&other);

    other.begin_transaction().unwrap();
    assert!(other_pool.save(&item(&other_pool, "other")));

    pdo.begin_transaction().unwrap();
    pdo.exec("SET LOCAL lock_timeout = '100ms'").unwrap();
    let saved = pool.save(&item(&pool, "value"));
    assert_alive(&pdo);
    pdo.commit().unwrap();
    other.roll_back().unwrap();
    assert!(!saved);
}

/// `provideOperationsOnMissingTable()`.
#[rstest]
#[case::get_item(|pool: &PdoAdapter| { pool.get_item(b"key").unwrap(); })]
#[case::get_items(|pool: &PdoAdapter| { pool.get_items(&[b"key1", b"key2"]).unwrap(); })]
#[case::has_item(|pool: &PdoAdapter| { pool.has_item(b"key").unwrap(); })]
#[case::delete_item(|pool: &PdoAdapter| { pool.delete_item(b"key").unwrap(); })]
#[case::clear(|pool: &PdoAdapter| { pool.clear(); })]
#[case::clear_prefix(|pool: &PdoAdapter| { pool.clear_prefix(b"prefix"); })]
#[case::prune(|pool: &PdoAdapter| { pool.prune(); })]
fn testMissingTableDoesNotAbortPostgreSQLTransaction(#[case] operation: fn(&PdoAdapter)) {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    let pdo = server.pdo();
    let pool = pool_over(&pdo);

    pdo.begin_transaction().unwrap();
    operation(&pool);
    assert_alive(&pdo);
    assert!(pool.save(&item(&pool, "value")));
    pdo.commit().unwrap();

    assert_eq!(Value::from("value"), pool.get_item(b"key").unwrap().get());
}

#[test]
fn testFailedDeleteOfExpiredItemDoesNotAbortPostgreSQLTransaction() {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    let (pdo, other) = (server.pdo(), server.pdo());
    let pool = pool_over(&pdo);
    pool.create_table().unwrap();
    pdo.exec("INSERT INTO cache_items (item_id, item_data, item_lifetime, item_time) VALUES ('key', 'value', 1, 0)")
        .unwrap();

    other.begin_transaction().unwrap();
    other
        .exec("UPDATE cache_items SET item_time = 0 WHERE item_id = 'key'")
        .unwrap();

    pdo.begin_transaction().unwrap();
    pdo.exec("SET LOCAL lock_timeout = '100ms'").unwrap();
    let hit = pool.get_item(b"key").unwrap().is_hit();
    assert_alive(&pdo);
    pdo.commit().unwrap();
    other.roll_back().unwrap();
    assert!(!hit);
}

fn tag_aware_pool_over(pdo: &PdoConnection) -> PdoTagAwareAdapter {
    PdoTagAwareAdapter::create(
        ConnOrDsn::Pdo(pdo.clone()),
        b"",
        0,
        Options::default(),
        TagOptions::default(),
        None,
    )
    .unwrap()
}

#[test]
fn testInvalidateTagsWithMissingTablesDoesNotAbortPostgreSQLTransaction() {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    let pdo = server.pdo();
    let pool = tag_aware_pool_over(&pdo);

    pdo.begin_transaction().unwrap();
    assert!(pool.invalidate_tags(&[b"tag"]).unwrap());
    assert_alive(&pdo);
    assert!(pool.save(item(&pool, "value").tag(&Value::from("tag")).unwrap()));
    pdo.commit().unwrap();

    assert_eq!(Value::from("value"), pool.get_item(b"key").unwrap().get());
}

#[test]
fn testDeleteItemWithMissingTagsTableDoesNotAbortPostgreSQLTransaction() {
    let Some(server) = Server::new(Kind::PostgreSql) else {
        return;
    };
    let pdo = server.pdo();
    let pool = tag_aware_pool_over(&pdo);
    assert!(pool.save(item(&pool, "value").tag(&Value::from("tag")).unwrap()));
    pdo.exec("DROP TABLE cache_tags").unwrap();

    pdo.begin_transaction().unwrap();
    pool.delete_item(b"key").unwrap();
    assert_alive(&pdo);
    pdo.commit().unwrap();

    assert!(!pool.get_item(b"key").unwrap().is_hit());
}
