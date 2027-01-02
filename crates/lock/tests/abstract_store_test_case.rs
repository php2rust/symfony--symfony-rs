//! `AbstractStoreTestCase`: the tests every store passes, as functions of
//! the store under test and the concrete test class (`static::class`).
//!
//! Upstream: symfony/lock Test/AbstractStoreTestCase.php

use symfony_lock::Key;
use symfony_lock::persisting_store_interface::PersistingStoreInterface;

const METHOD: &str = "Symfony\\Component\\Lock\\Test\\AbstractStoreTestCase::";

/// `new Key(static::class.__METHOD__.$suffix)`.
fn key(class: &str, test: &str, suffix: &str) -> Key {
    Key::new(format!("{class}{METHOD}{test}{suffix}"))
}

/// `testSave`.
pub fn save(store: &dyn PersistingStoreInterface, class: &str) {
    let key = key(class, "testSave", "");
    assert!(!store.exists(&key).unwrap());
    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());
    store.delete(&key).unwrap();
    assert!(!store.exists(&key).unwrap());
}

/// `testSaveWithDifferentResources`.
pub fn save_with_different_resources(store: &dyn PersistingStoreInterface, class: &str) {
    let key1 = key(class, "testSaveWithDifferentResources", "1");
    let key2 = key(class, "testSaveWithDifferentResources", "2");

    store.save(&key1).unwrap();
    assert!(store.exists(&key1).unwrap());
    assert!(!store.exists(&key2).unwrap());

    store.save(&key2).unwrap();
    assert!(store.exists(&key1).unwrap());
    assert!(store.exists(&key2).unwrap());

    store.delete(&key1).unwrap();
    assert!(!store.exists(&key1).unwrap());
    assert!(store.exists(&key2).unwrap());

    store.delete(&key2).unwrap();
    assert!(!store.exists(&key1).unwrap());
    assert!(!store.exists(&key2).unwrap());
}

/// `testSaveWithDifferentKeysOnSameResources`.
pub fn save_with_different_keys_on_same_resources(
    store: &dyn PersistingStoreInterface,
    class: &str,
) {
    let key1 = key(class, "testSaveWithDifferentKeysOnSameResources", "");
    let key2 = key(class, "testSaveWithDifferentKeysOnSameResources", "");

    store.save(&key1).unwrap();
    assert!(store.exists(&key1).unwrap());
    assert!(!store.exists(&key2).unwrap());

    let e = store
        .save(&key2)
        .expect_err("The store shouldn't save the second key");
    assert!(e.is_conflicted(), "{e:?}");

    // The failure of previous attempt should not impact the state of current locks.
    assert!(store.exists(&key1).unwrap());
    assert!(!store.exists(&key2).unwrap());

    store.delete(&key1).unwrap();
    assert!(!store.exists(&key1).unwrap());
    assert!(!store.exists(&key2).unwrap());

    store.save(&key2).unwrap();
    assert!(!store.exists(&key1).unwrap());
    assert!(store.exists(&key2).unwrap());

    store.delete(&key2).unwrap();
    assert!(!store.exists(&key1).unwrap());
    assert!(!store.exists(&key2).unwrap());
}

/// `testSaveTwice`: just asserts it does not throw.
pub fn save_twice(store: &dyn PersistingStoreInterface, class: &str) {
    let key = key(class, "testSaveTwice", "");
    store.save(&key).unwrap();
    store.save(&key).unwrap();
    store.delete(&key).unwrap();
}

/// `testDeleteIsolated`.
pub fn delete_isolated(store: &dyn PersistingStoreInterface, class: &str) {
    let key1 = key(class, "testDeleteIsolated", "1");
    let key2 = key(class, "testDeleteIsolated", "2");

    store.save(&key1).unwrap();
    assert!(store.exists(&key1).unwrap());
    assert!(!store.exists(&key2).unwrap());

    store.delete(&key2).unwrap();
    assert!(store.exists(&key1).unwrap());
    assert!(!store.exists(&key2).unwrap());

    store.delete(&key1).unwrap();
}

/// `testAnotherKeyCannotRefreshTheLock`.
pub fn another_key_cannot_refresh_the_lock(store: &dyn PersistingStoreInterface, class: &str) {
    let owner = key(class, "testAnotherKeyCannotRefreshTheLock", "");
    store.save(&owner).unwrap();

    let result = store.put_off_expiration(&Key::new(owner.to_string()), 30.0);
    store.delete(&owner).unwrap();

    let e = result.expect_err("LockConflictedException");
    assert!(e.is_conflicted(), "{e:?}");
}
