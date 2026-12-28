//! Upstream: symfony/lock Tests/Store/StoreFactoryTest.php
//!
//! `validConnections` yields only the connections whose class or
//! extension is present; in this port that is the DSNs of the stores
//! that need no server (`in-memory`, `flock`, `flock://<dir>`, `null`),
//! the Redis and Memcached DSNs and connections, the PDO DSNs and the
//! Doctrine URLs (no `DynamoDB` or ext-sysvsem). None of them connects.

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_lock::exception::Exception;
use php2rs_rustfony_lock::pdo::{
    ERRMODE_EXCEPTION, Pdo, PdoException, PdoInterface, PdoResult, PdoStatementInterface,
};
use php2rs_rustfony_lock::php;
use php2rs_rustfony_lock::store::store_factory::Connection;
use php2rs_rustfony_lock::store::{
    FlockStore, StoreFactory, doctrine_dbal_mysql_store, doctrine_dbal_postgre_sql_store,
    doctrine_dbal_store, flock_store, in_memory_store, memcached_store, mysql_store, null_store,
    pdo_store, postgre_sql_store, redis_store,
};
use php2rust_doctrine_dbal::DriverManager;
use symfony_cache::php_redis::Redis;
use symfony_cache::redis_trait::RedisConnection;

/// The rows of `testCreateStore()` for `class_exists(Connection::class)`.
fn create_dbal_stores() {
    let valid_connections = [
        ("mysql://server.com/test", doctrine_dbal_store::CLASS),
        ("mysql2://server.com/test", doctrine_dbal_store::CLASS),
        ("pgsql://server.com/test", doctrine_dbal_store::CLASS),
        ("postgres://server.com/test", doctrine_dbal_store::CLASS),
        ("postgresql://server.com/test", doctrine_dbal_store::CLASS),
        ("sqlite:///tmp/test", doctrine_dbal_store::CLASS),
        ("sqlite3:///tmp/test", doctrine_dbal_store::CLASS),
        ("oci8://server.com/test", doctrine_dbal_store::CLASS),
        ("mssql://server.com/test", doctrine_dbal_store::CLASS),
        (
            "mysql+advisory://server.com/test",
            doctrine_dbal_mysql_store::CLASS,
        ),
        (
            "mysql2+advisory://server.com/test",
            doctrine_dbal_mysql_store::CLASS,
        ),
        (
            "pgsql+advisory://server.com/test",
            doctrine_dbal_postgre_sql_store::CLASS,
        ),
        (
            "postgres+advisory://server.com/test",
            doctrine_dbal_postgre_sql_store::CLASS,
        ),
        (
            "postgresql+advisory://server.com/test",
            doctrine_dbal_postgre_sql_store::CLASS,
        ),
    ];
    for (connection, expected_store_class) in valid_connections {
        let store = StoreFactory::create_store(connection).unwrap();
        assert_eq!(expected_store_class, store.debug_type(), "{connection}");
    }
}

#[test]
fn testCreateStore() {
    let valid_connections = [
        ("in-memory".to_owned(), in_memory_store::CLASS),
        ("flock".to_owned(), flock_store::CLASS),
        (
            format!("flock://{}", php::sys_get_temp_dir()),
            flock_store::CLASS,
        ),
        ("flock+remove".to_owned(), flock_store::CLASS),
        (
            format!("flock+remove://{}", php::sys_get_temp_dir()),
            flock_store::CLASS,
        ),
        ("null".to_owned(), null_store::CLASS),
    ];
    for (connection, expected_store_class) in valid_connections {
        let store = StoreFactory::create_store(&connection).unwrap();
        assert_eq!(expected_store_class, store.debug_type(), "{connection}");
    }

    // The Redis DSNs.
    let valid_connections = [
        "redis://localhost",
        "redis://localhost?lazy=1",
        "redis://localhost?redis_cluster=1",
        "redis://localhost?redis_cluster=1&lazy=1",
        "redis:?host[localhost]&host[localhost:6379]&redis_cluster=1",
    ];
    for connection in valid_connections {
        let store = StoreFactory::create_store(connection).unwrap();
        assert_eq!(redis_store::CLASS, store.debug_type(), "{connection}");
    }

    // `MemcachedAdapter::isSupported()`.
    let valid_connections = [
        "memcached://server.com",
        "memcached:?host[localhost]&host[localhost:12345]",
    ];
    for connection in valid_connections {
        let store = StoreFactory::create_store(connection).unwrap();
        assert_eq!(memcached_store::CLASS, store.debug_type(), "{connection}");
    }

    // `class_exists(\PDO::class)`.
    let valid_connections = [
        ("sqlite:/tmp/sqlite.db", pdo_store::CLASS),
        ("sqlite::memory:", pdo_store::CLASS),
        ("mysql:host=localhost;dbname=test;", pdo_store::CLASS),
        ("pgsql:host=localhost;dbname=test;", pdo_store::CLASS),
        (
            "pgsql+advisory:host=localhost;dbname=test;",
            postgre_sql_store::CLASS,
        ),
        (
            "mysql+advisory:host=localhost;dbname=test;",
            mysql_store::CLASS,
        ),
        ("oci:host=localhost;dbname=test;", pdo_store::CLASS),
        ("sqlsrv:server=localhost;Database=test", pdo_store::CLASS),
    ];
    for (connection, expected_store_class) in valid_connections {
        let store = StoreFactory::create_store(connection).unwrap();
        assert_eq!(expected_store_class, store.debug_type(), "{connection}");
    }

    create_dbal_stores();

    // The connection objects: `new \Redis()` and `new \Predis\Client()`.
    let predis = predis::Client::new(&Value::Null, &Value::Array(PhpArray::new())).unwrap();
    let valid_connections = [
        RedisConnection::Redis(Arc::new(Redis::new())),
        RedisConnection::Predis(predis),
    ];
    for connection in valid_connections {
        let store = StoreFactory::create_store_for(Connection::Redis(connection)).unwrap();
        assert_eq!(redis_store::CLASS, store.debug_type());
    }

    // `new \Memcached()`.
    let store = StoreFactory::create_store_for(Connection::Memcached(Arc::new(
        symfony_cache::php_memcached::Memcached::new(None),
    )))
    .unwrap();
    assert_eq!(memcached_store::CLASS, store.debug_type());
}

#[test]
fn testCreateStoreWithUnsupportedDsnDoesNotLeakCredentials() {
    let e = StoreFactory::create_store("unsupported://user:s3cr3t@localhost")
        .expect_err("An exception should have been thrown.");
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert_eq!("No lock store supports the given DSN.", e.message());
    assert!(!e.message().contains("s3cr3t"));
}

/// `new \PDO('sqlite::memory:')`.
fn sqlite() -> Connection {
    Connection::Pdo(Arc::new(Pdo::new("sqlite::memory:", None, None).unwrap()))
}

/// `DriverManager::getConnection(['driver' => $driver, ...])`.
fn dbal(driver: &str, params: &[(&str, Value)]) -> Connection {
    let mut connection = PhpArray::new();
    connection.insert("driver", Value::from(driver));
    for (name, value) in params {
        connection.insert(*name, value.clone());
    }
    Connection::Dbal(Arc::new(
        DriverManager::get_connection(connection, None).unwrap(),
    ))
}

fn assert_invalid_argument(e: &Exception, message: &str) {
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert_eq!(message, e.message());
}

/// `createPdoStub($driver)`: only its attributes are read.
#[derive(Debug)]
struct PdoStub(&'static str);

impl PdoInterface for PdoStub {
    fn err_mode(&self) -> i64 {
        ERRMODE_EXCEPTION
    }

    fn driver_name(&self) -> String {
        self.0.to_owned()
    }

    fn prepare(&self, _sql: &str) -> PdoResult<Box<dyn PdoStatementInterface>> {
        Err(PdoException::new("the connection is never used"))
    }

    fn exec(&self, _sql: &str) -> PdoResult<i64> {
        Err(PdoException::new("the connection is never used"))
    }

    fn in_transaction(&self) -> bool {
        false
    }
}

#[test]
fn testCreateStoreForPdoConnectionWithoutAdvisory() {
    let store = StoreFactory::create_store_for(sqlite()).unwrap();

    assert_eq!(pdo_store::CLASS, store.debug_type());
}

#[test]
fn testCreateAdvisoryStoreRejectsUnsupportedPdoDriver() {
    let e = StoreFactory::create_advisory_store_for(sqlite())
        .map(|_| ())
        .unwrap_err();
    assert_invalid_argument(
        &e,
        "The \"sqlite\" PDO driver does not support advisory locks.",
    );
}

#[test]
fn testCreateAdvisoryStoreForPgsqlPdoConnection() {
    let pdo = Connection::Pdo(Arc::new(PdoStub("pgsql")));
    let store = StoreFactory::create_advisory_store_for(pdo).unwrap();

    assert_eq!(postgre_sql_store::CLASS, store.debug_type());
}

#[test]
fn testCreateAdvisoryStoreForMysqlPdoConnection() {
    let pdo = Connection::Pdo(Arc::new(PdoStub("mysql")));
    let store = StoreFactory::create_advisory_store_for(pdo).unwrap();

    assert_eq!(mysql_store::CLASS, store.debug_type());
}

#[test]
fn testCreateStoreForDbalConnectionWithoutAdvisory() {
    let store = StoreFactory::create_store_for(dbal("pdo_pgsql", &[])).unwrap();

    assert_eq!(doctrine_dbal_store::CLASS, store.debug_type());
}

/// `advisoryDbalPlatforms()`.
#[test]
fn testCreateAdvisoryStoreForDbalConnection() {
    let cases = [
        ("pdo_pgsql", "16.0", doctrine_dbal_postgre_sql_store::CLASS),
        ("pdo_mysql", "8.0.0", doctrine_dbal_mysql_store::CLASS),
        (
            "pdo_mysql",
            "10.6.0-MariaDB",
            doctrine_dbal_mysql_store::CLASS,
        ),
    ];
    for (driver, server_version, expected_store_class) in cases {
        let connection = dbal(driver, &[("serverVersion", Value::from(server_version))]);
        let store = StoreFactory::create_advisory_store_for(connection).unwrap();
        assert_eq!(expected_store_class, store.debug_type(), "{server_version}");
    }
}

#[test]
fn testCreateAdvisoryStoreRejectsUnsupportedDbalPlatform() {
    let connection = dbal("pdo_sqlite", &[("memory", Value::Bool(true))]);

    let e = StoreFactory::create_advisory_store_for(connection)
        .map(|_| ())
        .unwrap_err();
    assert_invalid_argument(
        &e,
        "The \"Doctrine\\DBAL\\Platforms\\SQLitePlatform\" platform does not support advisory locks.",
    );
}

/// The store that `createStore()` gives is not read by its private
/// properties: it removes its lock file on release, or keeps it.
#[test]
fn testCreateFlockStoreRemovingTheLockFileOnRelease() {
    let removes = |dsn: &str, dir: &str| {
        let key = php2rs_rustfony_lock::Key::new(crate::support::method(
            "Store\\StoreFactoryTest",
            "testCreateFlockStoreRemovingTheLockFileOnRelease",
        ));
        let file = FlockStore::new(Some(dir)).unwrap().file_name(&key);
        let store = StoreFactory::create_store(dsn).unwrap();
        store.save(&key).unwrap();
        assert!(std::path::Path::new(&file).exists(), "{dsn}");
        store.delete(&key).unwrap();
        !std::path::Path::new(&file).exists()
    };
    let dir = php::sys_get_temp_dir();

    assert!(!removes("flock", &dir));
    assert!(removes("flock+remove", &dir));
    assert!(removes(&format!("flock+remove://{dir}"), &dir));
}
