//! Upstream: symfony/lock Tests/Store/StoreFactoryTest.php
//!
//! `validConnections` yields only the connections whose class or
//! extension is present; in this port that is the DSNs of the stores
//! that need no server: `in-memory`, `flock`, `flock://<dir>` and `null`
//! (no `\Redis`, `\Memcached`, `\PDO`, Doctrine DBAL, `DynamoDB` or
//! ext-sysvsem). `new \Predis\Client()` has no counterpart.

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_cache::php_redis::Redis;
use symfony_cache::redis_trait::RedisConnection;
use symfony_lock::php;
use symfony_lock::store::store_factory::Connection;
use symfony_lock::store::{StoreFactory, flock_store, in_memory_store, null_store, redis_store};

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
