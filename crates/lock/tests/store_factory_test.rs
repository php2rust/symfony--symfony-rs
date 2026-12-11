//! Upstream: symfony/lock Tests/Store/StoreFactoryTest.php
//!
//! `validConnections` yields only the connections whose class or
//! extension is present; in this port that is the DSNs of the stores
//! that need no server: `in-memory`, `flock`, `flock://<dir>` and `null`
//! (no `\Redis`, `\Memcached`, `\PDO`, Doctrine DBAL, `DynamoDB` or
//! ext-sysvsem). `new \Predis\Client()` has no counterpart.

use symfony_lock::php;
use symfony_lock::store::{StoreFactory, flock_store, in_memory_store, null_store};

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
