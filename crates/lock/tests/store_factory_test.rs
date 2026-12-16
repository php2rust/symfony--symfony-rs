//! Upstream: symfony/lock Tests/Store/StoreFactoryTest.php
//!
//! `validConnections` yields only the connections whose class or
//! extension is present; in this port that is the DSNs of the stores
//! that need no server (`in-memory`, `flock`, `flock://<dir>`, `null`),
//! the Redis and Memcached DSNs and connections, the PDO DSNs and the
//! Doctrine URLs (no `DynamoDB` or ext-sysvsem). None of them connects.

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_cache::php_redis::Redis;
use symfony_cache::redis_trait::RedisConnection;
use symfony_lock::php;
use symfony_lock::store::store_factory::Connection;
use symfony_lock::store::{
    StoreFactory, doctrine_dbal_postgre_sql_store, doctrine_dbal_store, flock_store,
    in_memory_store, memcached_store, null_store, pdo_store, postgre_sql_store, redis_store,
};

#[test]
fn testCreateStore() {
    let valid_connections = [
        ("in-memory".to_owned(), in_memory_store::CLASS),
        ("flock".to_owned(), flock_store::CLASS),
        (
            format!("flock://{}", php::sys_get_temp_dir()),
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
        ("oci:host=localhost;dbname=test;", pdo_store::CLASS),
        ("sqlsrv:server=localhost;Database=test", pdo_store::CLASS),
    ];
    for (connection, expected_store_class) in valid_connections {
        let store = StoreFactory::create_store(connection).unwrap();
        assert_eq!(expected_store_class, store.debug_type(), "{connection}");
    }

    // `class_exists(Connection::class)`.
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
