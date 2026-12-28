//! Upstream: symfony/lock Tests/LockFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_lock::lock_factory::DEFAULT_TTL;
use php2rs_rustfony_lock::{Key, LockFactory, LockInterface};
use psr_log::NullLogger;

use crate::support::{Kind, MockStore};

fn store() -> Arc<MockStore> {
    Arc::new(MockStore::new(Kind::Persisting).returns("exists", &[]))
}

#[test]
fn testCreateLock() {
    let store = store();
    let mut factory = LockFactory::new(store.shared());
    factory.set_logger(Arc::new(NullLogger));

    let lock1 = factory.create_lock("foo", DEFAULT_TTL, true);
    let lock2 = factory.create_lock("foo", DEFAULT_TTL, true);

    // Assert lock1 and lock2 don't share the same state.
    lock1.acquire(false).unwrap();
    lock2.acquire(false).unwrap();

    let keys = store.calls("save");
    assert_eq!(2, keys.len());
    assert!(!keys[0].key.same(&keys[1].key));
}

#[test]
fn testCreateLockFromKey() {
    let store = store();
    let mut factory = LockFactory::new(store.shared());
    factory.set_logger(Arc::new(NullLogger));

    let key = Key::new("foo");
    let lock1 = factory.create_lock_from_key(key.clone(), DEFAULT_TTL, true);
    let lock2 = factory.create_lock_from_key(key, DEFAULT_TTL, true);

    // Assert lock1 and lock2 share the same state.
    lock1.acquire(false).unwrap();
    lock2.acquire(false).unwrap();

    let keys = store.calls("save");
    assert_eq!(2, keys.len());
    assert!(keys[0].key.same(&keys[1].key));
}
