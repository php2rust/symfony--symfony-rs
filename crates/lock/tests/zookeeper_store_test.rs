//! Upstream: symfony/lock Tests/Store/ZookeeperStoreTest.php
//!
//! The `\Zookeeper` is this crate's `ZooKeeper` client. The tests need a
//! server at `ZOOKEEPER_HOST`, port 2181, and skip without one; they run
//! one at a time. Each store has its own session, which ends (and removes
//! the session's nodes) when the store is dropped.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::store::StoreFactory;
use php2rs_rustfony_lock::store::store_factory::Connection;
use php2rs_rustfony_lock::store::zookeeper_store::{self, ZookeeperStore};
use php2rs_rustfony_lock::zookeeper::Zookeeper;

use crate::{
    abstract_store_test_case as base, fresh_key_test_trait as fresh, unserializable_test_trait,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\ZookeeperStoreTest";

/// The server, and the lock of the class's tests; `None` (the test skips)
/// when `ZOOKEEPER_HOST` is not set or its server does not answer.
fn setup() -> Option<(String, MutexGuard<'static, ()>)> {
    static GUARD: Mutex<()> = Mutex::new(());
    let host = std::env::var("ZOOKEEPER_HOST").unwrap_or_default();
    if host.is_empty() || std::net::TcpStream::connect(format!("{host}:2181")).is_err() {
        eprintln!("skipped: no ZooKeeper server at ZOOKEEPER_HOST");
        return None;
    }
    Some((host, GUARD.lock().unwrap_or_else(PoisonError::into_inner)))
}

/// `getStore()`.
fn get_store(host: &str) -> php2rs_rustfony_lock::Store {
    let zookeeper_server = format!("{host}:2181");

    let zookeeper = Zookeeper::new(&zookeeper_server);

    let store = StoreFactory::create_store_for(Connection::Zookeeper(Arc::new(zookeeper))).unwrap();
    assert_eq!(zookeeper_store::CLASS, store.debug_type());
    store
}

#[test]
fn testSave() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::save(&*get_store(&host), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::save_with_different_resources(&*get_store(&host), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::save_with_different_keys_on_same_resources(&*get_store(&host), CLASS);
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::another_key_cannot_refresh_the_lock(&*get_store(&host), CLASS);
}

#[test]
fn testSaveTwice() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::save_twice(&*get_store(&host), CLASS);
}

#[test]
fn testDeleteIsolated() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    base::delete_isolated(&*get_store(&host), CLASS);
}

#[test]
fn testUnserializableKey() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    unserializable_test_trait::unserializable_key(&*get_store(&host));
}

#[test]
fn testCreateConnection() {
    // provideValidConnectionString
    let cases = [
        ("single host", "zookeeper://localhost:2181"),
        (
            "single multiple host",
            "zookeeper://localhost:2181,localhost:2181",
        ),
        (
            "with extra attributes",
            "zookeeper://localhost:2181/path?option=value",
        ),
    ];
    for (name, connection_string) in cases {
        assert!(
            ZookeeperStore::create_connection(connection_string).is_ok(),
            "{name}"
        );
    }
}

/// Saves, checks and deletes a lock on `resource`.
fn save_and_delete(resource: &str) {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let store = get_store(&host);
    let key = Key::new(resource);

    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());

    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

#[test]
fn testSaveSucceedsWhenPathContainsMoreThanOneNode() {
    save_and_delete("/baseNode/lockNode");
}

#[test]
fn testSaveSucceedsWhenPathContainsOneNode() {
    save_and_delete("/baseNode");
}

#[test]
fn testSaveSucceedsWhenPathsContainSameFirstNode() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    let store = get_store(&host);
    let resource = "foo/bar";
    let key = Key::new(resource);

    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());

    let resource2 = "foo";
    let key2 = Key::new(resource2);

    assert!(!store.exists(&key2).unwrap());
    store.save(&key2).unwrap();
    assert!(store.exists(&key2).unwrap());

    store.delete(&key2).unwrap();
    assert!(!store.exists(&key2).unwrap());

    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

#[test]
fn testRootPathIsLockable() {
    save_and_delete("/");
}

#[test]
fn testEmptyStringIsLockable() {
    save_and_delete("");
}

#[test]
fn testExistsOnFreshKeyDoesNotCreateState() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    fresh::exists_on_fresh_key_does_not_create_state(&*get_store(&host));
}

#[test]
fn testDeleteOnFreshKeyDoesNotCreateState() {
    let Some((host, _guard)) = setup() else {
        return;
    };
    fresh::delete_on_fresh_key_does_not_create_state(&*get_store(&host));
}
