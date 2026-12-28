//! Upstream: symfony/lock Tests/Store/FlockStoreTest.php

use std::fs;
use std::path::Path;

use php2rs_rustfony_lock::persisting_store_interface::{
    PersistingStoreInterface, SharedLockStoreInterface,
};
use php2rs_rustfony_lock::store::FlockStore;
use php2rs_rustfony_lock::{Key, php};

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
