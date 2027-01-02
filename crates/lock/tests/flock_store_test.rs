//! Upstream: symfony/lock Tests/Store/FlockStoreTest.php

use std::fs;
use std::path::Path;
use std::sync::Arc;

use php2rs_rustfony_lock::persisting_store_interface::{
    PersistingStoreInterface, SharedLockStoreInterface,
};
use php2rs_rustfony_lock::store::{CombinedStore, FlockStore};
use php2rs_rustfony_lock::strategy::ConsensusStrategy;
use php2rs_rustfony_lock::{Key, Store, php};

use crate::{
    abstract_store_test_case as base, blocking_store_test_trait as blocking,
    shared_lock_store_test_trait as shared, unserializable_test_trait as unserializable,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\FlockStoreTest";

fn get_store() -> FlockStore {
    FlockStore::new(None).unwrap()
}

#[test]
fn testSave() {
    base::save(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentResources() {
    base::save_with_different_resources(&get_store(), CLASS);
}

#[test]
fn testSaveWithDifferentKeysOnSameResources() {
    base::save_with_different_keys_on_same_resources(&get_store(), CLASS);
}

#[test]
fn testAnotherKeyCannotRefreshTheLock() {
    base::another_key_cannot_refresh_the_lock(&get_store(), CLASS);
}

#[test]
fn testSaveTwice() {
    base::save_twice(&get_store(), CLASS);
}

#[test]
fn testDeleteIsolated() {
    base::delete_isolated(&get_store(), CLASS);
}

#[test]
fn testBlockingLocks() {
    blocking::blocking_locks(get_store);
}

#[test]
fn testSharedLockReadFirst() {
    shared::shared_lock_read_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockWriteFirst() {
    shared::shared_lock_write_first(&get_store(), CLASS);
}

#[test]
fn testSharedLockReleaseReadLockFirstWriteSecondReadThird() {
    shared::shared_lock_release_read_lock_first_write_second_read_third(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromote() {
    shared::shared_lock_promote(&get_store(), CLASS);
}

#[test]
fn testSharedLockPromoteAllowed() {
    shared::shared_lock_promote_allowed(&get_store(), CLASS);
}

#[test]
fn testSharedLockDemote() {
    shared::shared_lock_demote(&get_store(), CLASS);
}

#[test]
fn testUnserializableKey() {
    unserializable::unserializable_key(&get_store());
}

/// Upstream skips the test for root (`getenv('USER')` empty or `root`).
fn skipped_for_superuser() -> bool {
    std::env::var("USER").map_or(true, |user| user.is_empty() || user == "root")
}

#[test]
fn testConstructWhenRepositoryCannotBeCreated() {
    if skipped_for_superuser() {
        // markTestSkipped('This test will fail if run under superuser').
        return;
    }
    let e = FlockStore::new(Some("/a/b/c/d/e")).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert_eq!(
        "The FlockStore directory \"/a/b/c/d/e\" does not exist and cannot be created.",
        e.message()
    );
}

#[test]
fn testConstructWhenRepositoryIsNotWriteable() {
    if skipped_for_superuser() {
        // markTestSkipped('This test will fail if run under superuser').
        return;
    }
    let e = FlockStore::new(Some("/")).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
    assert_eq!(
        "The FlockStore directory \"/\" is not writable.",
        e.message()
    );
}

#[test]
fn testConstructWithSubdir() {
    let dir = format!("{}/sf-flock", php::sys_get_temp_dir());
    FlockStore::new(Some(&dir)).unwrap();
    assert!(Path::new(&dir).is_dir());

    // Cleanup.
    let _ = fs::remove_dir(&dir);
}

#[test]
fn testFailedPromotionReleasesTheReadLock() {
    let store = get_store();
    let resource = format!("{CLASS}::testFailedPromotionReleasesTheReadLock");
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store.save_read(&key1).unwrap();
    store.save_read(&key2).unwrap();

    let e = store
        .save(&key1)
        .expect_err("The store shouldn't promote a read lock shared with another key");
    assert!(e.is_conflicted(), "{e:?}");

    assert!(!store.exists(&key1).unwrap());
    assert!(store.exists(&key2).unwrap());

    store.delete(&key1).unwrap();
    store.delete(&key2).unwrap();

    store.save(&key1).unwrap();
    assert!(store.exists(&key1).unwrap());

    store.delete(&key1).unwrap();
}

/// `strtr(substr(base64_encode(hash('sha256', $key, true)), 0, 7), '/', '_')`.
fn hash(key: &Key) -> String {
    php::base64_encode(&php::sha256(key.resource().as_bytes()))
        .chars()
        .take(7)
        .map(|c| if c == '/' { '_' } else { c })
        .collect()
}

#[test]
fn testSaveSanitizeName() {
    let store = get_store();

    let key = Key::new("<?php echo \"% hello word ! %\" ?>");

    let file = format!(
        "{}/sf.-php-echo-hello-word-.{}.lock",
        php::sys_get_temp_dir(),
        hash(&key)
    );
    // Ensure the file does not exist before the store.
    let _ = fs::remove_file(&file);

    store.save(&key).unwrap();

    assert!(Path::new(&file).exists());

    store.delete(&key).unwrap();
}

#[test]
fn testSaveSanitizeLongName() {
    let store = get_store();

    let key = Key::new(CLASS.repeat(100));

    let file = format!(
        "{}/sf.Symfony-Component-Lock-Tests-Store-FlockStoreTestS.{}.lock",
        php::sys_get_temp_dir(),
        hash(&key)
    );
    // Ensure the file does not exist before the store.
    let _ = fs::remove_file(&file);

    store.save(&key).unwrap();

    assert!(Path::new(&file).exists());

    store.delete(&key).unwrap();
}

/// The `finally` block of `testCombinedStoreLocksEachDirectory`.
struct RemoveDirectories([String; 3]);

impl Drop for RemoveDirectories {
    fn drop(&mut self) {
        for directory in &self.0 {
            let _ = fs::remove_dir_all(directory);
        }
    }
}

#[test]
fn testCombinedStoreLocksEachDirectory() {
    let directories = ["a", "b", "c"].map(|name| {
        format!(
            "{}/sf_lock_combined_{name}_{:x}",
            php::sys_get_temp_dir(),
            php::random_int(0, i64::MAX)
        )
    });
    let stores = directories
        .iter()
        .map(|directory| Arc::new(FlockStore::new(Some(directory)).unwrap()) as Store)
        .collect();
    let _finally = RemoveDirectories(directories);
    let store = CombinedStore::new(stores, Arc::new(ConsensusStrategy)).unwrap();

    let resource = format!("{CLASS}::testCombinedStoreLocksEachDirectory");
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    store.save(&key1).unwrap();
    assert!(store.exists(&key1).unwrap());

    let result = store.save(&key2);
    store.delete(&key1).unwrap();
    store.delete(&key2).unwrap();

    let e = result.expect_err("LockConflictedException");
    assert!(e.is_conflicted(), "{e:?}");
}
