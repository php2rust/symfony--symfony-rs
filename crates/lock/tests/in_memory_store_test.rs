//! Upstream: symfony/lock Tests/Store/InMemoryStoreTest.php

use php2rs_rustfony_lock::store::InMemoryStore;

use crate::{
    abstract_store_test_case as base, fresh_key_test_trait as fresh,
    shared_lock_store_test_trait as shared,
};

const CLASS: &str = "Symfony\\Component\\Lock\\Tests\\Store\\InMemoryStoreTest";

fn get_store() -> InMemoryStore {
    InMemoryStore::new()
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
fn testExistsOnFreshKeyDoesNotCreateState() {
    fresh::exists_on_fresh_key_does_not_create_state(&get_store());
}

#[test]
fn testDeleteOnFreshKeyDoesNotCreateState() {
    fresh::delete_on_fresh_key_does_not_create_state(&get_store());
}
