//! Upstream: symfony/lock Tests/Store/NullStoreTest.php

use symfony_lock::Key;
use symfony_lock::persisting_store_interface::PersistingStoreInterface;
use symfony_lock::store::NullStore;

#[test]
fn testExistsAlwaysReturnsFalse() {
    let store = NullStore::new();
    let key = Key::new("foo");

    assert!(!store.exists(&key).unwrap());
}

#[test]
fn testSaveDoesNothing() {
    let store = NullStore::new();
    let key = Key::new("foo");

    store.save(&key).unwrap();

    assert!(!store.exists(&key).unwrap());
}
