//! Upstream: symfony/lock Tests/Store/NullStoreTest.php

use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface;
use php2rs_rustfony_lock::store::NullStore;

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
